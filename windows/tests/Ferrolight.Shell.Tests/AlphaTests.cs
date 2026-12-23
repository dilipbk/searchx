using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Heat's tints, made from the design tokens, as the Panel's hand-copied brushes had them.</summary>
public class AlphaTests
{
    [Theory]
    [InlineData(Tokens.Opacity.Tile.Light, 0x0F)]
    [InlineData(Tokens.Opacity.Drop.Top, 0x2E)]
    [InlineData(Tokens.Opacity.Drop.Bottom, 0x1A)]
    [InlineData(Tokens.Opacity.Glow.Light.Centre, 0x4D)]
    [InlineData(Tokens.Opacity.Glow.Light.Middle, 0x14)]
    [InlineData(Tokens.Opacity.Glow.Dark.Centre, 0x47)]
    public void A_tokens_opacity_is_the_alpha_the_brushes_had(double opacity, int alpha) =>
        Assert.Equal(alpha, Alpha.Of(opacity));

    [Fact]
    public void The_drops_edge_is_full_heat() =>
        // Rule C8: it was 0x99, 60%.
        Assert.Equal(0xFF, Alpha.Of(Tokens.Opacity.Drop.Edge));
}
