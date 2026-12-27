using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using Windows.UI.Text;

namespace Ferrolight.App;

/// <summary>
/// The design tokens (ADR 0014) as the app's XAML resources, so the Panel's XAML
/// names a token wherever it would write a number. Added once, before any window
/// is made, as StaticResource is looked up when a window loads.
/// Heat's tinted brushes are made here for the light and dark themes, as XAML
/// cannot give a colour a token's opacity; a contrast theme's are the system's
/// colours, in the Panel's own XAML, and plain Heat comes from Tokens.xaml.
/// </summary>
internal static class TokenResources
{
    // Flick's glow (ADR 0013), as the Mac draws it: a little below the middle,
    // Molten at its centre fading through Ember to nothing. Flick's own geometry,
    // like its drawing, not a token.
    private const double GlowCentreY = 0.56, GlowRadiusY = 0.44, GlowMiddle = 0.55;

    public static void AddTo(ResourceDictionary resources)
    {
        var panel = new (string Key, object Value)[]
        {
            ("FontCaption", Tokens.Font.Caption),
            ("FontBody", Tokens.Font.Body),
            ("FontAnswer", Tokens.Font.Answer),
            ("FontQuery", Tokens.Font.Query),
            ("WeightEmphasis", new FontWeight { Weight = Tokens.Weight.Emphasis }),
            ("WeightAnswer", new FontWeight { Weight = Tokens.Weight.Answer }),
            ("IconSide", Tokens.Panel.IconSide),
            // A glyph fills its icon's box less the symbol inset, as on the Mac.
            ("IconGlyphSize", Tokens.Panel.IconSide - 2 * Tokens.Panel.SymbolInset),
            ("PreviewSymbolSize", Tokens.Panel.PreviewSymbol),
            ("IconTextGap", Tokens.Panel.IconTextGap),
            ("LineGap", Tokens.Panel.LineGap),
            ("PreviewGap", Tokens.Panel.PreviewGap),
            ("NotationGap", Tokens.Panel.PreviewGap / 2),
            ("ParagraphGap", Tokens.Panel.ParagraphGap),
            ("SeparatorSize", Tokens.Panel.Separator),
            ("FieldRowHeight", new GridLength(Tokens.Panel.FieldHeight)),
            ("FieldPadding", new Thickness(PanelLayout.FieldLeading, 0, PanelLayout.FieldLeading, 0)),
            ("FieldNoteMargin", new Thickness(Tokens.Panel.IconTextGap, 0, 0, 0)),
            ("RowContentPadding", new Thickness(Tokens.Panel.RowPadding, 0, Tokens.Panel.RowPadding, 0)),
            ("ListPadding", new Thickness(Tokens.Panel.Inset, PanelLayout.ListPadding, Tokens.Panel.Inset, PanelLayout.ListPadding)),
            ("SwatchEdge", new Thickness(Tokens.Panel.Edge)),
            ("WordGapBefore", new Thickness(Tokens.Layout.WordGap, 0, 0, 0)),
            ("WordGapAfter", new Thickness(0, 0, Tokens.Layout.WordGap, 0)),
            ("PreviewPadding", new Thickness(Tokens.Panel.PreviewPadding)),
            ("PreviewEdge", new Thickness(Tokens.Panel.Separator, 0, 0, 0)),
            // The space between the picture and the name under it, less the line gap the rows already keep.
            ("PreviewPictureMargin", new Thickness(0, 0, 0, Tokens.Panel.PreviewGap - Tokens.Panel.LineGap)),
            ("TipGlowMargin", new Thickness(0, 0, 0, Tokens.Panel.PreviewGap - Tokens.Panel.ParagraphGap)),
            ("DropRadius", new CornerRadius(Tokens.Radius.Drop)),
            // Under a contrast theme Heat's edges are drawn twice as wide, with no tint.
            ("ContrastEdgeThickness", new Thickness(2 * Tokens.Panel.Edge)),
        };
        foreach (var (key, value) in panel)
        {
            resources[key] = value;
        }
        resources.ThemeDictionaries["Light"] = Heat(Tokens.Color.Heat.Light, Colour(Black, Tokens.Opacity.Tile.Light), Tokens.Opacity.Glow.Light.Centre, Tokens.Opacity.Glow.Light.Middle);
        resources.ThemeDictionaries["Dark"] = Heat(Tokens.Color.Heat.Dark, Colour(White, Tokens.Opacity.Tile.Dark), Tokens.Opacity.Glow.Dark.Centre, Tokens.Opacity.Glow.Dark.Middle);
    }

    private const uint Black = 0xFF000000, White = 0xFFFFFFFF;

    /// <summary>Heat's tinted brushes for a theme whose Heat is <paramref name="heat"/>, with Flick's glow at its strengths, and the fill of the neutral <paramref name="tile"/>.</summary>
    private static ResourceDictionary Heat(uint heat, Color tile, double glowCentre, double glowMiddle) => new()
    {
        ["ScopeTileBrush"] = new SolidColorBrush(tile),
        // The ring around what has the keyboard, in every window; a contrast theme keeps the system's (rule I6).
        ["SystemControlFocusVisualPrimaryBrush"] = new SolidColorBrush(Colour(heat, 1)),
        // More at its top than at its bottom, as on the Mac.
        ["HeatDropTintBrush"] = new LinearGradientBrush
        {
            StartPoint = new(0, 0),
            EndPoint = new(0, 1),
            GradientStops =
            {
                new GradientStop { Offset = 0, Color = Colour(heat, Tokens.Opacity.Drop.Top) },
                new GradientStop { Offset = 1, Color = Colour(heat, Tokens.Opacity.Drop.Bottom) },
            },
        },
        // At full strength, as the tint alone cannot show the selection (rule C8).
        ["HeatDropEdgeBrush"] = new SolidColorBrush(Colour(heat, Tokens.Opacity.Drop.Edge)),
        ["HeatEdgeThickness"] = new Thickness(Tokens.Panel.Edge),
        // Molten at the glow's centre and Ember around it, in both themes.
        ["TipGlowBrush"] = new RadialGradientBrush
        {
            Center = new(0.5, GlowCentreY),
            GradientOrigin = new(0.5, GlowCentreY),
            RadiusX = 0.5,
            RadiusY = GlowRadiusY,
            GradientStops =
            {
                new GradientStop { Offset = 0, Color = Colour(Tokens.Color.Heat.Dark, glowCentre) },
                new GradientStop { Offset = GlowMiddle, Color = Colour(Tokens.Color.Heat.Light, glowMiddle) },
                new GradientStop { Offset = 1, Color = Colour(Tokens.Color.Heat.Light, 0) },
            },
        },
    };

    /// <summary><paramref name="argb"/>, 0xAARRGGBB, at <paramref name="opacity"/>.</summary>
    internal static Color Colour(uint argb, double opacity) =>
        Color.FromArgb(Alpha.Of(opacity), (byte)(argb >> 16), (byte)(argb >> 8), (byte)argb);
}
