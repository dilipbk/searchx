using System.Text;
using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// The clipboard history through the wrapper: opened with a key the app keeps,
/// recorded into, listed by the clipboard Scope, read back whole to paste, and
/// managed. The core decides every refusal and the order (ADR 0004); these
/// check the wrapper carries each across intact.
/// </summary>
public sealed class ClipboardTests : IDisposable
{
    private static readonly DateTimeOffset Now = DateTimeOffset.UtcNow;

    private readonly TempFolder _data = new("clipboard");

    public void Dispose() => _data.Dispose();

    private static byte[] Key(byte fill) => Enumerable.Repeat(fill, Core.ClipboardKeyLength).ToArray();

    private Core Opened(byte keyFill = 7)
    {
        var core = new Core();
        Assert.Equal(OpenClipboardOutcome.Opened, core.OpenClipboard(_data.Path, Key(keyFill)));
        return core;
    }

    private static Copied Text(string text, DateTimeOffset? at = null) =>
        new(ContentKind.Text) { Text = text, CopiedAt = at ?? Now, SourceAppId = @"C:\Windows\notepad.exe", SourceAppName = "Notepad" };

    private static List<Result> Entries(Core core, string words = "") => core.Search("/clipboard " + words, 50).ToList();

    [Fact]
    public void While_no_history_is_open_the_clipboard_Scope_says_it_is_off_and_nothing_is_kept()
    {
        using var core = new Core();

        var notice = Assert.Single(Entries(core));
        Assert.Equal(Kind.Clipboard, notice.Kind);
        Assert.Equal("Clipboard history is off", notice.Name);
        Assert.Equal("Turn it on from Ferrolight's icon in the notification area", notice.Note);
        Assert.False(notice.IsChoosable);
        Assert.Null(notice.Entry);
        Assert.Equal(RecordClipboardOutcome.Off, core.RecordClipboard(Text("hello"), out _));
        Assert.False(core.ClipboardPaused);
    }

    [Fact]
    public void A_key_that_is_not_32_bytes_is_refused()
    {
        using var core = new Core();

        Assert.Equal(OpenClipboardOutcome.Failed, core.OpenClipboard(_data.Path, new byte[16]));
    }

    [Fact]
    public void What_is_recorded_is_listed_newest_first_with_its_app_time_and_content()
    {
        using var core = Opened();

        Assert.Equal(RecordClipboardOutcome.Added, core.RecordClipboard(Text("first", Now.AddMinutes(-5)), out var firstId));
        Assert.Equal(RecordClipboardOutcome.Added, core.RecordClipboard(Text("second"), out var secondId));
        Assert.NotEqual(0, firstId);
        Assert.NotEqual(firstId, secondId);

        var entries = Entries(core);
        Assert.Equal(["second", "first"], entries.Select(e => e.Name));
        var newest = entries[0];
        Assert.Equal(Kind.Clipboard, newest.Kind);
        Assert.True(newest.IsChoosable);
        Assert.NotNull(newest.Entry);
        Assert.Equal(secondId, newest.Entry.Id);
        Assert.Equal("Notepad", newest.Entry.SourceApp);
        Assert.Equal(ContentKind.Text, newest.Entry.Content);
        Assert.False(newest.Entry.Pinned);
        Assert.Equal(Now.ToUnixTimeMilliseconds(), newest.Entry.CopiedAt.ToUnixTimeMilliseconds());
        Assert.False(newest.IsSame(entries[1]));
        Assert.True(newest.IsSame(Entries(core)[0]));
    }

    [Fact]
    public void An_empty_history_says_nothing_is_copied_yet()
    {
        using var core = Opened();

        var notice = Assert.Single(Entries(core));
        Assert.Equal("Nothing copied yet", notice.Name);
        Assert.False(notice.IsChoosable);
    }

    [Fact]
    public void Copying_the_same_text_again_moves_its_entry_to_the_top()
    {
        using var core = Opened();
        core.RecordClipboard(Text("again", Now.AddMinutes(-2)), out var id);
        core.RecordClipboard(Text("between", Now.AddMinutes(-1)), out _);

        Assert.Equal(RecordClipboardOutcome.MovedToTop, core.RecordClipboard(Text("again"), out var movedId));

        Assert.Equal(id, movedId);
        Assert.Equal(["again", "between"], Entries(core).Select(e => e.Name));
    }

    [Fact]
    public void A_concealed_copy_with_nothing_read_is_refused()
    {
        using var core = Opened();

        Assert.Equal(RecordClipboardOutcome.Concealed, core.RecordClipboard(new Copied(ContentKind.None) { Concealed = true, CopiedAt = Now }, out var id));

        Assert.Equal(0, id);
        Assert.Equal("Nothing copied yet", Assert.Single(Entries(core)).Name);
    }

    [Fact]
    public void Rich_text_is_listed_by_its_plain_form_and_read_back_with_every_form()
    {
        using var core = Opened();
        var html = Encoding.UTF8.GetBytes("Version:0.9\r\n<b>bold</b>");
        var rtf = Encoding.ASCII.GetBytes(@"{\rtf1 {\b bold}}");

        Assert.Equal(RecordClipboardOutcome.Added, core.RecordClipboard(
            new Copied(ContentKind.RichText) { Text = "bold", Html = html, Rtf = rtf, CopiedAt = Now, SourceAppName = "WordPad" },
            out var id));

        var listed = Assert.Single(Entries(core));
        Assert.Equal("bold", listed.Name);
        Assert.Equal(ContentKind.RichText, listed.Entry!.Content);
        var read = core.ClipboardEntry(id);
        Assert.NotNull(read);
        Assert.Equal(ContentKind.RichText, read.Content);
        Assert.Equal("bold", read.Text);
        Assert.Equal(html, read.Html);
        Assert.Equal(rtf, read.Rtf);
        Assert.Equal("WordPad", read.SourceAppName);
    }

    [Fact]
    public void An_image_is_read_back_byte_for_byte_with_its_format_and_size()
    {
        using var core = Opened();
        byte[] png = [0x89, (byte)'P', (byte)'N', (byte)'G', 1, 2, 3, 4, 5];

        core.RecordClipboard(new Copied(ContentKind.Image) { Image = png, ImageFormat = ImageFormat.Png, ImageWidth = 640, ImageHeight = 480, CopiedAt = Now }, out var id);

        Assert.Equal("Image 640 × 480", Assert.Single(Entries(core)).Name);
        var read = core.ClipboardEntry(id)!;
        Assert.Equal(ContentKind.Image, read.Content);
        Assert.Equal(png, read.Image);
        Assert.Equal(ImageFormat.Png, read.ImageFormat);
        Assert.Equal(640u, read.ImageWidth);
        Assert.Equal(480u, read.ImageHeight);
        Assert.Null(read.Html);
        Assert.Empty(read.Paths);
    }

    [Fact]
    public void An_entry_says_what_it_is_to_a_person()
    {
        using var core = Opened();
        ClipboardEntry Listed(Copied copied)
        {
            core.RecordClipboard(copied, out var id);
            return Entries(core).Single(e => e.Entry!.Id == id).Entry!;
        }

        Assert.Equal((EntryType.Text, 0u, false), Shown(Listed(Text("Hello"))));
        Assert.Equal((EntryType.Link, 0u, false), Shown(Listed(Text("https://example.com"))));
        Assert.Equal((EntryType.Colour, 0xF5A524FFu, false), Shown(Listed(Text("#F5A524"))));
        Assert.Equal((EntryType.Video, 0u, false), Shown(Listed(new Copied(ContentKind.Files) { Paths = ["/a/b.mp4"], CopiedAt = Now })));
        Assert.Equal((EntryType.Image, 0u, true), Shown(Listed(new Copied(ContentKind.Files) { Paths = ["/a/b.jpg"], CopiedAt = Now })));

        static (EntryType, uint, bool) Shown(ClipboardEntry entry) => (entry.Type, entry.Colour, entry.HasPicture);
    }

    [Fact]
    public void Copied_files_are_listed_by_their_names_and_read_back_with_their_full_paths()
    {
        using var core = Opened();
        string[] paths = [@"C:\Users\me\Documents\Report.docx", @"C:\Users\me\Pictures\Ünïcode café"];

        core.RecordClipboard(new Copied(ContentKind.Files) { Paths = paths, CopiedAt = Now, SourceAppName = "File Explorer" }, out var id);

        var listed = Assert.Single(Entries(core));
        Assert.Contains("Report.docx", listed.Name);
        Assert.Equal(ContentKind.Files, listed.Entry!.Content);
        Assert.Equal(paths, core.ClipboardEntry(id)!.Paths);
    }

    [Fact]
    public void Words_after_the_Scope_narrow_the_entries()
    {
        using var core = Opened();
        core.RecordClipboard(Text("an invoice number", Now.AddMinutes(-1)), out _);
        core.RecordClipboard(Text("a phone number"), out _);

        Assert.Equal(["an invoice number"], Entries(core, "invoice").Select(e => e.Name));
    }

    [Fact]
    public void A_pinned_entry_is_listed_first_and_survives_clearing()
    {
        using var core = Opened();
        core.RecordClipboard(Text("keep me", Now.AddMinutes(-1)), out var keep);
        core.RecordClipboard(Text("lose me"), out _);

        Assert.True(core.PinClipboardEntry(keep, true));

        var entries = Entries(core);
        Assert.Equal(["keep me", "lose me"], entries.Select(e => e.Name));
        Assert.True(entries[0].Entry!.Pinned);
        Assert.True(core.ClearClipboard());
        Assert.Equal(["keep me"], Entries(core).Select(e => e.Name));
        Assert.True(core.ClearClipboard(pinnedToo: true));
        Assert.Equal("Nothing copied yet", Assert.Single(Entries(core)).Name);
    }

    [Fact]
    public void Unpinning_and_deleting_an_entry_that_is_gone_return_false()
    {
        using var core = Opened();
        core.RecordClipboard(Text("brief"), out var id);

        Assert.True(core.DeleteClipboardEntry(id));

        Assert.False(core.DeleteClipboardEntry(id));
        Assert.False(core.PinClipboardEntry(id, false));
        Assert.Null(core.ClipboardEntry(id));
    }

    [Fact]
    public void An_entry_deleted_is_put_back_until_it_is_forgotten()
    {
        using var core = Opened();
        core.RecordClipboard(Text("brief"), out var id);
        core.DeleteClipboardEntry(id);

        Assert.Equal(id, core.UndoDeleteClipboardEntry());
        Assert.NotNull(core.ClipboardEntry(id));
        Assert.Equal(0, core.UndoDeleteClipboardEntry());

        core.DeleteClipboardEntry(id);
        Assert.True(core.ForgetDeletedClipboardEntries());
        Assert.Equal(0, core.UndoDeleteClipboardEntry());
    }

    [Fact]
    public void A_pause_refuses_copies_and_is_still_on_when_the_history_is_opened_again()
    {
        using (var core = Opened())
        {
            Assert.True(core.SetClipboardPaused(true));
            Assert.True(core.ClipboardPaused);
            Assert.Equal(RecordClipboardOutcome.Paused, core.RecordClipboard(Text("while paused"), out _));
            Assert.Equal("Clipboard history is paused; resume it from Ferrolight's icon in the notification area", Assert.Single(Entries(core)).Note);
        }

        using var reopened = Opened();
        Assert.True(reopened.ClipboardPaused);
        Assert.True(reopened.SetClipboardPaused(false));
        Assert.Equal(RecordClipboardOutcome.Added, reopened.RecordClipboard(Text("resumed"), out _));
    }

    [Fact]
    public void Closing_keeps_what_is_kept_for_when_it_is_opened_again()
    {
        using var core = Opened();
        core.RecordClipboard(Text("still here"), out _);

        Assert.True(core.CloseClipboard());

        Assert.Equal("Clipboard history is off", Assert.Single(Entries(core)).Name);
        Assert.Equal(OpenClipboardOutcome.Opened, core.OpenClipboard(_data.Path, Key(7)));
        Assert.Equal(["still here"], Entries(core).Select(e => e.Name));
    }

    [Fact]
    public void Another_key_is_told_apart_and_erasing_starts_over()
    {
        using (var core = Opened(keyFill: 1))
        {
            core.RecordClipboard(Text("secret"), out _);
        }

        using var other = new Core();
        Assert.Equal(OpenClipboardOutcome.WrongKey, other.OpenClipboard(_data.Path, Key(2)));
        Assert.True(other.EraseClipboard(_data.Path));
        Assert.Equal(OpenClipboardOutcome.Opened, other.OpenClipboard(_data.Path, Key(2)));
        Assert.Equal("Nothing copied yet", Assert.Single(Entries(other)).Name);
    }

    [Fact]
    public void Entries_older_than_the_days_kept_are_forgotten()
    {
        using var core = Opened();
        core.RecordClipboard(Text("last week", Now.AddDays(-8)), out _);
        core.RecordClipboard(Text("today"), out _);

        Assert.False(core.SetClipboardRetention(0));
        Assert.True(core.SetClipboardRetention(7));

        Assert.Equal(["today"], Entries(core).Select(e => e.Name));
    }

    [Fact]
    public void The_days_kept_are_a_number_setting_the_core_applies_itself()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.Equal(OpenClipboardOutcome.Opened, core.OpenClipboard(_data.Path, Key(7)));
        core.RecordClipboard(Text("two days ago", Now.AddDays(-2)), out _);
        Assert.Equal(30u, core.SettingNumber("clipboard.keep_days"));

        Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("clipboard.keep_days", 1u));

        Assert.Equal(1u, core.SettingNumber("clipboard.keep_days"));
        Assert.Equal("Nothing copied yet", Assert.Single(Entries(core)).Name);
        Assert.Equal(SetSettingOutcome.Invalid, core.SetSetting("clipboard.keep_days", 0u));
    }

    [Fact]
    public void Whether_to_keep_a_history_is_unset_until_it_is_chosen()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));

        Assert.Null(core.SettingBool("clipboard.keep_history"));
        Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("clipboard.keep_history", true));
        Assert.True(core.SettingBool("clipboard.keep_history"));
    }
}
