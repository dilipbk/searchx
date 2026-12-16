using Ferrolight.Shell;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Graphics;
using Windows.UI;

namespace Ferrolight.App;

/// <summary>
/// For the pictures only: a window of bright and dark stripes over the whole
/// work area, standing in for a photo wallpaper behind the panel, so a picture
/// of the real window shows whether its grey text can still be read through
/// the acrylic. The same stripes as the Mac's glass screenshots.
/// </summary>
internal sealed class BackdropWindow : Window
{
    /// <summary>
    /// From the left and repeated: white, a pale sky, sand, a mid grey, a dark
    /// rock and a deep blue, so every row crosses the lightest and the darkest of a photo.
    /// </summary>
    private static readonly Color[] Stripes =
    [
        Color.FromArgb(255, 255, 255, 255),
        Color.FromArgb(255, 207, 227, 245),
        Color.FromArgb(255, 232, 201, 160),
        Color.FromArgb(255, 138, 138, 138),
        Color.FromArgb(255, 43, 41, 41),
        Color.FromArgb(255, 26, 51, 102),
    ];

    /// <summary>A stripe's width in effective pixels, as the Mac's 80 points.</summary>
    private const double StripeWidth = 80;

    private BackdropWindow(PixelRect area, double scale)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal };
        var count = (int)Math.Ceiling(area.Width / scale / StripeWidth) + 1;
        for (var i = 0; i < count; i++)
        {
            row.Children.Add(new Rectangle
            {
                Width = StripeWidth,
                Height = area.Height / scale,
                Fill = new SolidColorBrush(Stripes[i % Stripes.Length]),
            });
        }
        Content = row;
        var presenter = OverlappedPresenter.Create();
        presenter.IsResizable = false;
        presenter.IsMaximizable = false;
        presenter.IsMinimizable = false;
        presenter.SetBorderAndTitleBar(false, false);
        AppWindow.SetPresenter(presenter);
        AppWindow.IsShownInSwitchers = false;
        AppWindow.MoveAndResize(new RectInt32(area.X, area.Y, area.Width, area.Height));
    }

    /// <summary>Shows the stripes over <paramref name="area"/>, behind whatever is shown after it.</summary>
    public static BackdropWindow Cover(PixelRect area, double scale)
    {
        var window = new BackdropWindow(area, scale);
        window.Activate();
        return window;
    }
}
