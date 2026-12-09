using Xunit;
using static Ferrolight.Shell.ClipboardFormatNames;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// What one copy is recorded as, from the names of the formats on the clipboard:
/// never what Ferrolight put there itself, nothing of what a password manager
/// marked, and otherwise one kind, decided here and refused or kept by the core.
/// </summary>
public sealed class ClipboardReadingTests
{
    private static CopyReading Read(params string[] formats) => ClipboardReading.Read(formats, canIncludeInHistory: null);

    [Fact]
    public void Plain_text_is_text()
    {
        Assert.Equal(CopyReading.Text, Read(UnicodeText, "CF_TEXT", "CF_LOCALE"));
    }

    [Fact]
    public void Text_with_an_HTML_or_RTF_form_is_rich_text()
    {
        Assert.Equal(CopyReading.RichText, Read(UnicodeText, Html));
        Assert.Equal(CopyReading.RichText, Read(UnicodeText, Rtf));
        Assert.Equal(CopyReading.RichText, Read(Rtf, Html, UnicodeText));
    }

    [Fact]
    public void An_HTML_form_without_plain_text_is_not_rich_text()
    {
        Assert.Equal(CopyReading.Nothing, Read(Html));
    }

    [Fact]
    public void Copied_files_are_files_whatever_else_comes_with_them()
    {
        Assert.Equal(CopyReading.Files, Read(UnicodeText, Hdrop, "Shell IDList Array", Dib));
    }

    [Fact]
    public void An_image_is_read_from_its_PNG_form_when_it_has_one()
    {
        Assert.Equal(CopyReading.Png, Read(Dib, Png, "CF_BITMAP"));
    }

    [Fact]
    public void An_image_with_only_a_bitmap_is_read_from_its_DIB()
    {
        // Print Screen puts nothing else.
        Assert.Equal(CopyReading.Dib, Read("CF_BITMAP", Dib, DibV5));
        Assert.Equal(CopyReading.Dib, Read(DibV5));
    }

    [Fact]
    public void Text_with_a_picture_of_it_is_text_not_an_image()
    {
        // Spreadsheet cells come with a picture of the cells too, which is not what was meant.
        Assert.Equal(CopyReading.RichText, Read(UnicodeText, Html, Rtf, Dib, "CF_BITMAP"));
        Assert.Equal(CopyReading.Text, Read(UnicodeText, Png));
    }

    [Fact]
    public void An_image_with_HTML_but_no_text_is_an_image()
    {
        // A browser's Copy image.
        Assert.Equal(CopyReading.Png, Read(Html, Png, Dib));
    }

    [Fact]
    public void A_copy_a_password_manager_marks_is_concealed_and_nothing_else_is_read()
    {
        Assert.Equal(CopyReading.Concealed, Read(UnicodeText, ExcludeFromMonitoring));
        Assert.Equal(CopyReading.Concealed, Read(UnicodeText, ViewerIgnore));
        Assert.Equal(CopyReading.Concealed, ClipboardReading.Read([UnicodeText, CanIncludeInHistory], canIncludeInHistory: 0));
    }

    [Fact]
    public void A_copy_allowed_in_the_clipboard_history_is_read()
    {
        Assert.Equal(CopyReading.Text, ClipboardReading.Read([UnicodeText, CanIncludeInHistory], canIncludeInHistory: 1));
    }

    [Fact]
    public void A_mark_whose_value_cannot_be_read_counts_as_concealing()
    {
        // Better to miss a copy than to keep a password.
        Assert.Equal(CopyReading.Concealed, ClipboardReading.Read([UnicodeText, CanIncludeInHistory], canIncludeInHistory: null));
    }

    [Fact]
    public void What_Ferrolight_pasted_itself_is_left_alone()
    {
        Assert.Equal(CopyReading.Own, Read(UnicodeText, Own));
        Assert.Equal(CopyReading.Own, Read(UnicodeText, Own, ExcludeFromMonitoring));
    }

    [Fact]
    public void An_empty_clipboard_or_one_with_nothing_kept_is_nothing()
    {
        Assert.Equal(CopyReading.Nothing, Read());
        Assert.Equal(CopyReading.Nothing, Read("CF_ENHMETAFILE", "Embed Source"));
    }
}
