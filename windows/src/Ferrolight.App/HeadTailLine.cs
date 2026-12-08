using Windows.Foundation;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;

namespace Ferrolight.App;

/// <summary>
/// One line of text in two parts, its first child then its second, side by
/// side, so a line too long for its row is cut in its middle, which WinUI's
/// text cannot do (#77). The second part, the tail, is kept whole unless it
/// alone is wider than half the line or than what the first part leaves; the
/// first, the head, gets the rest and cuts itself at its end. Each part is a
/// <see cref="TextBlock"/> with <c>CharacterEllipsis</c> trimming.
/// </summary>
internal sealed partial class HeadTailLine : Panel
{
    protected override Size MeasureOverride(Size availableSize)
    {
        if (Children.Count != 2)
        {
            return default;
        }
        var (head, tail) = (Children[0], Children[1]);
        var width = availableSize.Width;
        head.Measure(new Size(double.PositiveInfinity, availableSize.Height));
        var headWhole = head.DesiredSize.Width;
        // The tail has half the line, or all that the whole head leaves if that is more.
        var tailRoom = double.IsInfinity(width) ? width : Math.Max(width / 2, width - headWhole);
        tail.Measure(new Size(tailRoom, availableSize.Height));
        var headRoom = double.IsInfinity(width) ? width : Math.Max(0, width - tail.DesiredSize.Width);
        head.Measure(new Size(headRoom, availableSize.Height));
        return new Size(head.DesiredSize.Width + tail.DesiredSize.Width, Math.Max(head.DesiredSize.Height, tail.DesiredSize.Height));
    }

    protected override Size ArrangeOverride(Size finalSize)
    {
        if (Children.Count != 2)
        {
            return finalSize;
        }
        var (head, tail) = (Children[0], Children[1]);
        var tailWidth = Math.Min(tail.DesiredSize.Width, finalSize.Width);
        var headWidth = Math.Min(head.DesiredSize.Width, finalSize.Width - tailWidth);
        head.Arrange(new Rect(0, 0, headWidth, finalSize.Height));
        tail.Arrange(new Rect(headWidth, 0, tailWidth, finalSize.Height));
        return finalSize;
    }
}
