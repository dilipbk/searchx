using System.Text;
using Ferrolight.Shell;
using Xunit;
using static Ferrolight.Shell.ClipboardFormatNames;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The clipboard history's Windows side, on the real clipboard and with Windows'
/// own imaging and DPAPI: copies read as the apps that make them put them, what
/// a password manager marks left unread, entries written back to paste, images
/// kept as PNG, and the key protected for the person.
/// </summary>
[Collection(ClipboardCollection.Name)]
public sealed class ClipboardHistoryTests : IDisposable
{
    private readonly TempFolder _data = new("clipboard-win32");

    public void Dispose() => _data.Dispose();

    private static void OnClipboard(Action<nint> work)
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "The clipboard needs Windows.");
        Wait.OnSta(() =>
        {
            using var window = new MessageWindow((_, _, _) => false);
            work(window.Handle);
        });
    }

    [Fact]
    public void Plain_text_another_app_copies_is_read_as_text()
    {
        OnClipboard(owner =>
        {
            Assert.Equal(CopyOutcome.Copied, Clipboard.CopyText(owner, "日本語 · ünïcode"));

            var read = ClipboardContent.Read(owner);

            Assert.NotNull(read);
            Assert.Equal(CopyReading.Text, read.Reading);
            Assert.Equal("日本語 · ünïcode", read.Text);
        });
    }

    [Fact]
    public void Text_with_HTML_and_RTF_is_read_as_rich_text_with_both_forms_up_to_their_ends()
    {
        OnClipboard(owner =>
        {
            var html = Encoding.UTF8.GetBytes("Version:0.9\r\nStartHTML:0\r\n<b>bold</b>");
            var rtf = Encoding.ASCII.GetBytes(@"{\rtf1 {\b bold}}");
            Assert.Equal(CopyOutcome.Copied, ClipboardContent.PutAsAnotherApp(owner,
                [(UnicodeText, Encoding.Unicode.GetBytes("bold\0")), (Html, [.. html, 0]), (Rtf, [.. rtf, 0, 0])]));

            var read = ClipboardContent.Read(owner)!;

            Assert.Equal(CopyReading.RichText, read.Reading);
            Assert.Equal("bold", read.Text);
            Assert.Equal(html, read.Html);
            Assert.Equal(rtf, read.Rtf);
        });
    }

    [Fact]
    public void A_copy_a_password_manager_marks_is_concealed_and_its_text_is_not_read()
    {
        OnClipboard(owner =>
        {
            Assert.Equal(CopyOutcome.Copied, ClipboardContent.PutAsAnotherApp(owner,
                [(UnicodeText, Encoding.Unicode.GetBytes("hunter2\0")), (ExcludeFromMonitoring, [0])]));

            var read = ClipboardContent.Read(owner)!;

            Assert.Equal(CopyReading.Concealed, read.Reading);
            Assert.Equal("", read.Text);
        });
    }

    [Fact]
    public void A_copy_kept_out_of_Windows_own_clipboard_history_is_concealed_too()
    {
        OnClipboard(owner =>
        {
            Assert.Equal(CopyOutcome.Copied, ClipboardContent.PutAsAnotherApp(owner,
                [(UnicodeText, Encoding.Unicode.GetBytes("123456\0")), (CanIncludeInHistory, BitConverter.GetBytes(0u))]));
            Assert.Equal(CopyReading.Concealed, ClipboardContent.Read(owner)!.Reading);

            Assert.Equal(CopyOutcome.Copied, ClipboardContent.PutAsAnotherApp(owner,
                [(UnicodeText, Encoding.Unicode.GetBytes("fine\0")), (CanIncludeInHistory, BitConverter.GetBytes(1u))]));
            Assert.Equal(CopyReading.Text, ClipboardContent.Read(owner)!.Reading);
        });
    }

    [Fact]
    public void Copied_files_are_read_with_their_full_paths()
    {
        OnClipboard(owner =>
        {
            string[] paths = [@"C:\Users\Public\one.txt", @"C:\Users\Public\Ünïcode folder"];
            Assert.Equal(CopyOutcome.Copied, ClipboardContent.PutAsAnotherApp(owner, [(Hdrop, ClipboardWriting.DropFiles(paths))]));

            var read = ClipboardContent.Read(owner)!;

            Assert.Equal(CopyReading.Files, read.Reading);
            Assert.Equal(paths, read.Paths);
        });
    }

    [Fact]
    public void What_Ferrolight_puts_to_paste_is_marked_as_its_own_with_every_form()
    {
        OnClipboard(owner =>
        {
            var content = new PasteContent("bold", [1, 2], [3, 4], null, [@"C:\a.txt"]);

            Assert.Equal(CopyOutcome.Copied, ClipboardContent.Write(owner, content, dib: null));

            var formats = ClipboardContent.FormatNames(owner);
            Assert.Contains(Own, formats);
            Assert.Contains(UnicodeText, formats);
            Assert.Contains(Html, formats);
            Assert.Contains(Rtf, formats);
            Assert.Contains(Hdrop, formats);
            Assert.Equal(CopyReading.Own, ClipboardContent.Read(owner)!.Reading);
            Assert.Equal("bold", Clipboard.ReadText(owner));
        });
    }

    [Fact]
    public void A_snippet_put_to_paste_is_marked_for_every_clipboard_history_to_leave_alone()
    {
        OnClipboard(owner =>
        {
            Assert.Equal(CopyOutcome.Copied, ClipboardContent.Write(owner, ClipboardWriting.ForSnippet("12 Example Street\nKathmandu"), dib: null));

            var formats = ClipboardContent.FormatNames(owner);
            Assert.Subset(formats.ToHashSet(), new HashSet<string> { Own, ExcludeFromMonitoring, CanIncludeInHistory, CanUploadToCloud, UnicodeText });
            Assert.Equal(CopyReading.Own, ClipboardContent.Read(owner)!.Reading);
            Assert.Equal("12 Example Street\r\nKathmandu", Clipboard.ReadText(owner));
        });
    }

    [Fact]
    public void Plain_text_pasted_has_no_formatting_forms()
    {
        OnClipboard(owner =>
        {
            Assert.Equal(CopyOutcome.Copied, ClipboardContent.Write(owner, new PasteContent("plain", null, null, null, []), dib: null));

            var formats = ClipboardContent.FormatNames(owner);
            Assert.DoesNotContain(Html, formats);
            Assert.DoesNotContain(Rtf, formats);
        });
    }

    [Fact]
    public void A_bitmap_copied_as_a_DIB_is_kept_as_a_PNG_of_the_same_pixels()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Windows' imaging needs Windows.");
        // Two by two, top-down BGRA, opaque: red, green, blue, white.
        byte[] bgra = [0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255];
        var dib = ClipboardImages.DibFromBgra(2, 2, bgra);

        var kept = ImageCodec.DibToPng(dib);

        Assert.NotNull(kept);
        Assert.Equal(2, kept.Value.Width);
        Assert.Equal(2, kept.Value.Height);
        Assert.Equal((2u, 2u), ClipboardImages.PngSize(kept.Value.Png));
        var decoded = ImageCodec.Decode(kept.Value.Png)!;
        Assert.Equal(bgra, decoded.Bgra);
    }

    [Fact]
    public void A_PNG_pasted_is_offered_as_a_DIB_too()
    {
        OnClipboard(owner =>
        {
            var png = ImageCodec.EncodePng(new DecodedImage(1, 1, [10, 20, 30, 255]))!;
            var decoded = ImageCodec.Decode(png)!;

            Assert.Equal(CopyOutcome.Copied, ClipboardContent.Write(owner, new PasteContent(null, null, null, png, []),
                ClipboardImages.DibFromBgra(decoded.Width, decoded.Height, decoded.Bgra)));

            var formats = ClipboardContent.FormatNames(owner);
            Assert.Contains(Png, formats);
            Assert.Contains(Dib, formats);
        });
    }

    [Fact]
    public void Something_that_is_no_image_decodes_to_nothing()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Windows' imaging needs Windows.");

        Assert.Null(ImageCodec.Decode("not an image"u8));
        Assert.Null(ImageCodec.DibToPng(new byte[10]));
    }

    [Fact]
    public void The_key_is_kept_protected_and_read_back()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "DPAPI needs Windows.");
        var file = new ClipboardKeyFile(_data.At(ClipboardKeyFile.FileName));
        var key = Enumerable.Range(0, 32).Select(i => (byte)i).ToArray();

        Assert.Equal(KeyRead.Missing, file.TryRead(out _));
        Assert.True(file.Save(key));

        Assert.Equal(KeyRead.Found, file.TryRead(out var read));
        Assert.Equal(key, read);
        // Not kept as it is.
        Assert.False(File.ReadAllBytes(file.Path).AsSpan().IndexOf(key) >= 0);
    }

    [Fact]
    public void A_key_file_DPAPI_cannot_unprotect_is_unreadable()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "DPAPI needs Windows.");
        var path = _data.At(ClipboardKeyFile.FileName);
        File.WriteAllBytes(path, new byte[64]);

        Assert.Equal(KeyRead.Unreadable, new ClipboardKeyFile(path).TryRead(out var key));
        Assert.Empty(key);
    }

    [Fact]
    public void Ferrolight_can_type_into_its_own_windows()
    {
        OnClipboard(owner =>
        {
            Assert.NotNull(ForegroundApp.OwnIntegrityLevel);
            Assert.True(ForegroundApp.CanTypeInto(owner));
            Assert.Equal(Environment.ProcessPath, ForegroundApp.ProgramPath(owner), ignoreCase: true);
        });
    }
}
