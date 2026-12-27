using System.Globalization;
using System.Text.RegularExpressions;

namespace Ferrolight.Shell;

/// <summary>
/// One of Flick's parts' path data (<see cref="FlickDrawing.Part.Data"/>), or the wordmark's, read
/// into figures, so the panel builds the geometry itself rather than through
/// XAML's converter of path markup. brand/tools/flick.py and draw.py write only absolute
/// M, L, C and Z after F1, the nonzero fill rule; anything else is refused.
/// </summary>
public static partial class FlickPath
{
    /// <summary>F1, a command letter, or a number.</summary>
    [GeneratedRegex(@"F1|[A-Za-z]|-?(?:\d+\.?\d*|\.\d+)")]
    private static partial Regex Tokens();

    /// <summary>A line to its one point, or a cubic curve through its two control points to its third.</summary>
    public sealed record Segment(IReadOnlyList<(double X, double Y)> Points)
    {
        public bool Equals(Segment? other) => other is not null && Points.SequenceEqual(other.Points);

        public override int GetHashCode() => Points.Count;
    }

    /// <summary>A figure: where it starts, its segments, and whether it closes back to its start.</summary>
    public sealed record Figure((double X, double Y) Start, IReadOnlyList<Segment> Segments, bool Closed);

    /// <exception cref="FormatException">The data holds something the script never writes.</exception>
    public static IReadOnlyList<Figure> Parse(string data)
    {
        var tokens = Tokens().Matches(data).Select(match => match.Value).ToArray();
        if (string.Concat(tokens).Length != data.Replace(" ", "", StringComparison.Ordinal).Length)
        {
            throw new FormatException($"Flick's path data holds something the script never writes: {data}");
        }
        var figures = new List<Figure>();
        (double X, double Y)? start = null;
        var segments = new List<Segment>();
        var closed = false;
        var at = 0;

        (double, double) Point()
        {
            if (at + 1 >= tokens.Length
                || !double.TryParse(tokens[at], NumberStyles.Float, CultureInfo.InvariantCulture, out var x)
                || !double.TryParse(tokens[at + 1], NumberStyles.Float, CultureInfo.InvariantCulture, out var y))
            {
                throw new FormatException($"Flick's path data has no point where one is due: {data}");
            }
            at += 2;
            return (x, y);
        }

        void EndFigure()
        {
            if (start is { } from)
            {
                figures.Add(new Figure(from, segments, closed));
            }
            (start, segments, closed) = (null, [], false);
        }

        while (at < tokens.Length)
        {
            var command = tokens[at++];
            switch (command)
            {
                case "F1" when at == 1:
                    break;
                case "M":
                    EndFigure();
                    start = Point();
                    break;
                case "L" when start is not null && !closed:
                    segments.Add(new Segment([Point()]));
                    break;
                case "C" when start is not null && !closed:
                    segments.Add(new Segment([Point(), Point(), Point()]));
                    break;
                case "Z" when start is not null:
                    closed = true;
                    break;
                default:
                    throw new FormatException($"Flick's path data holds \"{command}\" where the script writes none: {data}");
            }
        }
        EndFigure();
        return figures;
    }
}
