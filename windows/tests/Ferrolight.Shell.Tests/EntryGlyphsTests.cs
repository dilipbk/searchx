using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

public class EntryGlyphsTests
{
    [Fact]
    public void Every_type_of_clipboard_entry_has_a_glyph_of_its_own()
    {
        var glyphs = Enum.GetValues<EntryType>().Select(EntryGlyphs.For).ToList();

        Assert.Equal(13, glyphs.Count);
        Assert.DoesNotContain(ScopeGlyphs.Unknown, glyphs);
        Assert.Equal(glyphs.Count, glyphs.Distinct().Count());
    }
}
