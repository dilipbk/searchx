using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

public class ScopeGlyphsTests
{
    [Fact]
    public void Every_scope_the_core_offers_has_a_glyph_of_its_own()
    {
        using var core = new Boundary.Core();
        var glyphs = core.Search("/", 50).Where(result => result.Kind == Kind.Scope).Select(scope => ScopeGlyphs.For(scope.Name)).ToList();

        Assert.Equal(10, glyphs.Count);
        Assert.DoesNotContain(ScopeGlyphs.Unknown, glyphs);
        Assert.Equal(glyphs.Count, glyphs.Distinct().Count());
    }
}
