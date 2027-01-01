using System.Text;
using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// What is put on the clipboard to paste an entry: Enter pastes rich text as
/// plain text, Alt+Enter keeps its formatting; images and files go back in the
/// forms other apps take.
/// </summary>
public sealed class ClipboardWritingTests
{
    private static readonly byte[] SomeHtml = Encoding.UTF8.GetBytes("Version:0.9\r\n<b>bold</b>");
    private static readonly byte[] SomeRtf = Encoding.ASCII.GetBytes(@"{\rtf1 {\b bold}}");

    private static readonly Copied RichText = new(ContentKind.RichText) { Text = "bold", Html = SomeHtml, Rtf = SomeRtf };

    [Fact]
    public void Text_is_put_back_as_text()
    {
        var put = ClipboardWriting.ForPaste(new Copied(ContentKind.Text) { Text = "hello" }, keepFormatting: true);

        Assert.Equal("hello", put.Text);
        Assert.Null(put.Html);
        Assert.Null(put.Rtf);
        Assert.Null(put.Png);
        Assert.Empty(put.Files);
    }

    [Fact]
    public void A_snippet_has_the_line_ends_of_windows_and_every_mark_to_leave_it_alone()
    {
        var put = ClipboardWriting.ForSnippet("one\ntwo\r\nthree\rfour");

        Assert.Equal("one\r\ntwo\r\nthree\r\nfour", put.Text);
        var marks = ClipboardWriting.Marks(put).ToDictionary(mark => mark.Format, mark => mark.Data);
        Assert.Equal(
            [ClipboardFormatNames.CanIncludeInHistory, ClipboardFormatNames.CanUploadToCloud, ClipboardFormatNames.ExcludeFromMonitoring, ClipboardFormatNames.Own],
            marks.Keys.Order(StringComparer.Ordinal));
        // Each a DWORD of 0, which is no.
        Assert.Equal(new byte[4], marks[ClipboardFormatNames.CanIncludeInHistory]);
        Assert.Equal(new byte[4], marks[ClipboardFormatNames.CanUploadToCloud]);
    }

    [Fact]
    public void A_clipboard_entry_is_marked_only_as_ferrolights_own()
    {
        var put = ClipboardWriting.ForPaste(RichText, keepFormatting: false);

        Assert.Equal([ClipboardFormatNames.Own], ClipboardWriting.Marks(put).Select(mark => mark.Format));
    }

    [Fact]
    public void Enter_pastes_rich_text_as_plain_text()
    {
        var put = ClipboardWriting.ForPaste(RichText, keepFormatting: false);

        Assert.Equal("bold", put.Text);
        Assert.Null(put.Html);
        Assert.Null(put.Rtf);
    }

    [Fact]
    public void Alt_Enter_keeps_its_formatting()
    {
        var put = ClipboardWriting.ForPaste(RichText, keepFormatting: true);

        Assert.Equal("bold", put.Text);
        Assert.Equal(SomeHtml, put.Html);
        Assert.Equal(SomeRtf, put.Rtf);
    }

    [Fact]
    public void Rich_text_with_only_one_other_form_keeps_that_one()
    {
        var put = ClipboardWriting.ForPaste(RichText with { Rtf = null }, keepFormatting: true);

        Assert.Equal(SomeHtml, put.Html);
        Assert.Null(put.Rtf);
    }

    [Fact]
    public void An_image_kept_as_PNG_is_put_back_as_PNG()
    {
        byte[] png = [0x89, 0x50, 0x4E, 0x47];
        var put = ClipboardWriting.ForPaste(new Copied(ContentKind.Image) { Image = png, ImageFormat = ImageFormat.Png }, keepFormatting: false);

        Assert.Equal(png, put.Png);
        Assert.Null(put.Text);
    }

    [Fact]
    public void An_image_in_a_format_Windows_apps_do_not_take_is_not_put_back()
    {
        // Only a history kept on a Mac holds HEIC or TIFF; Windows keeps PNG.
        var put = ClipboardWriting.ForPaste(new Copied(ContentKind.Image) { Image = [1, 2, 3], ImageFormat = ImageFormat.Heic }, keepFormatting: false);

        Assert.True(put.IsEmpty);
    }

    [Fact]
    public void Files_are_put_back_as_files_with_their_paths_as_text()
    {
        string[] paths = [@"C:\one.txt", @"D:\two"];
        var put = ClipboardWriting.ForPaste(new Copied(ContentKind.Files) { Paths = paths }, keepFormatting: false);

        Assert.Equal(paths, put.Files);
        Assert.Equal("C:\\one.txt\r\nD:\\two", put.Text);
    }

    [Fact]
    public void Nothing_is_put_back_for_an_entry_with_nothing_in_it()
    {
        Assert.True(ClipboardWriting.ForPaste(new Copied(ContentKind.None), keepFormatting: false).IsEmpty);
        Assert.False(ClipboardWriting.ForPaste(new Copied(ContentKind.Text) { Text = "" }, keepFormatting: false).IsEmpty);
    }

    [Fact]
    public void Files_are_put_on_the_clipboard_as_a_DROPFILES_list_of_wide_paths()
    {
        var bytes = ClipboardWriting.DropFiles([@"C:\a.txt", @"D:\ü"]);

        Assert.Equal(20u, System.Buffers.Binary.BinaryPrimitives.ReadUInt32LittleEndian(bytes));
        Assert.Equal(1u, System.Buffers.Binary.BinaryPrimitives.ReadUInt32LittleEndian(bytes.AsSpan(16)));
        Assert.Equal("C:\\a.txt\0D:\\ü\0\0", Encoding.Unicode.GetString(bytes, 20, bytes.Length - 20));
    }
}
