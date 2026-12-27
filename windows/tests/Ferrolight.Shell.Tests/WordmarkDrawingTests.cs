using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The wordmark as brand/tools/draw.py writes it for Windows (issue #157): two paths the app reads as it reads Flick's.</summary>
public sealed class WordmarkDrawingTests
{
    [Fact]
    public void The_letters_and_the_droplet_are_read_and_stay_inside_their_box()
    {
        var letters = FlickPath.Parse(WordmarkDrawing.Letters);
        // The ten letters, with the counters of e, o and g, all closed.
        Assert.True(letters.Count >= 13, $"{letters.Count} figures");
        var drop = FlickPath.Parse(WordmarkDrawing.Droplet).Single();
        foreach (var figure in letters.Append(drop))
        {
            Assert.True(figure.Closed);
            foreach (var (x, y) in figure.Segments.SelectMany(segment => segment.Points).Append(figure.Start))
            {
                Assert.InRange(x, 0, WordmarkDrawing.Width);
                Assert.InRange(y, 0, WordmarkDrawing.Height);
            }
        }
    }
}
