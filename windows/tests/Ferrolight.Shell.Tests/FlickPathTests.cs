using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Flick's path data read into figures, so the panel builds each part's
/// geometry itself: the script writes only absolute M, L, C and Z, after F1.
/// </summary>
public sealed class FlickPathTests
{
    [Fact]
    public void Reads_lines_and_curves_into_figures()
    {
        var figures = FlickPath.Parse("F1 M52 138 L39 153 M93 145 C97.667 149.667 102.333 149.667 107 145 Z");

        Assert.Equal(2, figures.Count);
        Assert.Equal((52, 138), figures[0].Start);
        Assert.False(figures[0].Closed);
        Assert.Equal([new FlickPath.Segment([(39, 153)])], figures[0].Segments);
        Assert.Equal((93, 145), figures[1].Start);
        Assert.True(figures[1].Closed);
        Assert.Equal([(97.667, 149.667), (102.333, 149.667), (107, 145)], figures[1].Segments.Single().Points);
    }

    [Fact]
    public void Reads_every_part_of_flick()
    {
        foreach (var face in Enum.GetValues<FlickDrawing.Face>())
        {
            foreach (var part in FlickDrawing.FaceParts(face))
            {
                Assert.NotEmpty(FlickPath.Parse(part.Data));
            }
        }
        foreach (var sign in Enum.GetValues<FlickDrawing.Sign>())
        {
            foreach (var part in FlickDrawing.Parts(FlickDrawing.Face.Awake, FlickDrawing.Arm.Raised, sign))
            {
                var figures = FlickPath.Parse(part.Data);
                Assert.NotEmpty(figures);
                Assert.All(figures, figure => Assert.All(figure.Segments.SelectMany(segment => segment.Points),
                    point => Assert.True(point.X is >= 0 and <= 200 && point.Y is >= 0 and <= 200, $"{part.Name}: {point}")));
            }
        }
    }

    [Fact]
    public void Refuses_what_the_script_never_writes()
    {
        Assert.Throws<FormatException>(() => FlickPath.Parse("F1 M0 0 q1 1 2 2"));
        Assert.Throws<FormatException>(() => FlickPath.Parse("F1 L1 1"));
        Assert.Throws<FormatException>(() => FlickPath.Parse("F1 M0 0 C1 1 2 2"));
    }
}
