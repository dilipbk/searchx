using System.Globalization;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Flick, Ferrolight's character, as brand/tools/flick.py draws it for Windows
/// (ADR 0013, issue #194): every part XAML path data in a 200 × 200 box, y down.
/// </summary>
public class FlickDrawingTests
{
    [Fact]
    public void The_flame_runs_from_its_tip_to_its_round_base_and_is_filled_with_heat()
    {
        var (minX, minY, maxX, maxY) = Bounds(FlickDrawing.Body.Data);
        Assert.Equal(48, minX, 0.05);
        Assert.Equal(26, minY, 0.05);
        Assert.Equal(152, maxX, 0.05);
        Assert.Equal(180, maxY, 0.05);
        Assert.Equal(FlickDrawing.PaintKind.Flame, FlickDrawing.Body.Paint);
        Assert.Equal((100.0, 180.0), FlickDrawing.FlickerAnchor);
    }

    [Fact]
    public void Path_data_uses_the_nonzero_fill_rule_and_only_absolute_moves_lines_and_curves()
    {
        foreach (var part in AllParts())
        {
            Assert.StartsWith("F1 M", part.Data);
            Assert.Matches(@"^F1 [MLCZ0-9 .\-]+$", part.Data);
        }
    }

    [Fact]
    public void Each_part_that_moves_is_its_own_path()
    {
        Assert.Equal(
            ["shadow", "body", "highlight", "armLeft", "armRightRest", "cheeks",
             "eyeLeft", "eyeRight", "pupils", "glints", "mouth"],
            FlickDrawing.Parts(FlickDrawing.Face.Awake, FlickDrawing.Arm.Rest, null).Select(p => p.Name));
        var asleep = FlickDrawing.Parts(FlickDrawing.Face.Asleep, FlickDrawing.Arm.Rest, null).Select(p => p.Name).ToList();
        Assert.Contains("zLarge", asleep);
        Assert.Contains("zSmall", asleep);
        var clock = FlickDrawing.Parts(FlickDrawing.Face.Awake, FlickDrawing.Arm.Raised, FlickDrawing.Sign.Clock).Select(p => p.Name).ToList();
        Assert.Contains("armRightRaised", clock);
        Assert.Equal(["signCard", "clockFace", "clockHand", "clockShortHand"], clock.TakeLast(4));
    }

    [Fact]
    public void Every_sign_of_the_tips_is_drawn_inside_its_card()
    {
        Assert.Equal(12, Enum.GetValues<FlickDrawing.Sign>().Length);
        var (cx0, cy0, cx1, cy1) = Bounds(FlickDrawing.SignCard.Data);
        Assert.Equal((141, 74, 185, 118), ((int)Math.Round(cx0), (int)Math.Round(cy0), (int)Math.Round(cx1), (int)Math.Round(cy1)));
        foreach (var sign in Enum.GetValues<FlickDrawing.Sign>())
        {
            var parts = FlickDrawing.SignParts(sign);
            Assert.NotEmpty(parts);
            foreach (var part in parts)
            {
                var (x0, y0, x1, y1) = Bounds(part.Data);
                Assert.True(x0 >= cx0 - 0.001 && y0 >= cy0 - 0.001 && x1 <= cx1 + 0.001 && y1 <= cy1 + 0.001, $"{sign}: {part.Name}");
            }
        }
    }

    [Fact]
    public void The_pupils_rest_low_in_the_eyes_and_turn_up_to_4_points()
    {
        Assert.Equal([(84.0, 127.0), (116.0, 127.0)], FlickDrawing.PupilsRest);
        Assert.Equal(4, FlickDrawing.PupilTravel);
        Assert.Equal((148.0, 138.0), FlickDrawing.WaveAnchor);
        Assert.Equal((163.0, 96.0), FlickDrawing.ClockHandAnchor);
        Assert.Equal("F1 M163 96 L163 86", FlickDrawing.ClockHand.Data);
    }

    private static IEnumerable<FlickDrawing.Part> AllParts() =>
        Enum.GetValues<FlickDrawing.Face>().SelectMany(f => FlickDrawing.Parts(f, FlickDrawing.Arm.Rest, null))
            .Concat(Enum.GetValues<FlickDrawing.Sign>().SelectMany(s => FlickDrawing.Parts(FlickDrawing.Face.Awake, FlickDrawing.Arm.Raised, s)));

    /// <summary>The bounds of path data in absolute M, L, C and Z, its curves sampled.</summary>
    private static (double MinX, double MinY, double MaxX, double MaxY) Bounds(string data)
    {
        var tokens = data["F1 ".Length..].Replace("M", " M ").Replace("L", " L ").Replace("C", " C ").Replace("Z", " Z ")
            .Split(' ', StringSplitOptions.RemoveEmptyEntries);
        var points = new List<(double X, double Y)>();
        (double X, double Y) pen = (0, 0);
        double N(int i) => double.Parse(tokens[i], CultureInfo.InvariantCulture);
        for (var i = 0; i < tokens.Length;)
        {
            switch (tokens[i])
            {
                case "M" or "L":
                    pen = (N(i + 1), N(i + 2));
                    points.Add(pen);
                    i += 3;
                    break;
                case "C":
                    var (x1, y1, x2, y2, x3, y3) = (N(i + 1), N(i + 2), N(i + 3), N(i + 4), N(i + 5), N(i + 6));
                    for (var k = 1; k <= 200; k++)
                    {
                        var t = k / 200.0;
                        var u = 1 - t;
                        points.Add((u * u * u * pen.X + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t * t * t * x3,
                                    u * u * u * pen.Y + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t * t * t * y3));
                    }
                    pen = (x3, y3);
                    i += 7;
                    break;
                case "Z":
                    i += 1;
                    break;
                default:
                    throw new FormatException($"unexpected {tokens[i]} in {data}");
            }
        }
        return (points.Min(p => p.X), points.Min(p => p.Y), points.Max(p => p.X), points.Max(p => p.Y));
    }
}
