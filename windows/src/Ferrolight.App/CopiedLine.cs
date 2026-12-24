using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Foundation;
using Windows.Graphics;

namespace Ferrolight.App;

/// <summary>
/// Says what was copied, "Copied 138", for about a second in the place the panel
/// just left (rulebook, E11): as the panel hides, nothing else on the screen says
/// that it worked. It never takes the keyboard from the app in front. Narrator is
/// told by the panel, before it hides.
/// </summary>
internal sealed class CopiedLine : Window
{
    /// <summary>What is said once <paramref name="text"/> was copied.</summary>
    public static string Words(string text) => $"Copied {text}";

    private readonly TextBlock _words = new()
    {
        FontSize = Tokens.Font.Body,
        TextWrapping = TextWrapping.NoWrap,
        MaxLines = 1,
        HorizontalAlignment = HorizontalAlignment.Center,
        VerticalAlignment = VerticalAlignment.Center,
    };
    private readonly Grid _root = new();
    private readonly DispatcherQueueTimer _gone;

    public CopiedLine()
    {
        _root.Children.Add(_words);
        Content = _root;
        AppWindow.Title = "Ferrolight";
        var presenter = OverlappedPresenter.Create();
        presenter.IsResizable = false;
        presenter.IsMaximizable = false;
        presenter.IsMinimizable = false;
        presenter.IsAlwaysOnTop = true;
        // As the panel: a thin border and no title bar keep Windows 11's rounded corners and shadow.
        presenter.SetBorderAndTitleBar(true, false);
        AppWindow.SetPresenter(presenter);
        AppWindow.IsShownInSwitchers = false;
        WindowStyle.MakeToolWindow(Ui.Handle(this), takesKeyboard: false);
        SystemBackdrop = new DesktopAcrylicBackdrop();
        _gone = DispatcherQueue.CreateTimer();
        _gone.Interval = Tokens.Motion.Message.Shows;
        _gone.IsRepeating = false;
        _gone.Tick += (_, _) => Hide();
        // Hiding a window already closed would throw.
        Closed += (_, _) => _gone.Stop();
    }

    /// <summary>What the line says while it is shown; null while it is hidden.</summary>
    public string? Shown => AppWindow.IsVisible ? _words.Text : null;

    /// <summary>
    /// Says that <paramref name="text"/> was copied where <paramref name="panel"/> is:
    /// at its middle and top, as high as its field and at most as wide as its Results,
    /// the text cut in its middle to fit.
    /// </summary>
    public void Show(string text, PanelWindow panel)
    {
        _root.RequestedTheme = panel.DrawnTheme;
        double Measured(string words)
        {
            _words.Text = words;
            _words.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
            return Math.Ceiling(_words.DesiredSize.Width);
        }
        var words = MiddleCut.Cut(Words(text), PanelLayout.Width - 2 * Tokens.Panel.MessagePadding, Measured);
        var area = panel.ClientArea;
        var scale = panel.DisplayScale;
        var width = (int)Math.Round((Measured(words) + 2 * Tokens.Panel.MessagePadding) * scale);
        // Onto the panel's monitor first, as Windows rescales a window arriving on one at another scale.
        AppWindow.Move(new PointInt32(area.X, area.Y));
        Ui.SetClientSize(this, width, (int)Math.Round(PanelLayout.FieldHeightAt(panel.TextScale) * scale));
        // As wide as Windows made it, which may be more than asked for.
        Ui.MoveClientTo(this, area.X + (area.Width - WindowStyle.ClientArea(Ui.Handle(this)).Width) / 2, area.Y);
        AppWindow.Show(false);
        _gone.Stop();
        _gone.Start();
    }

    /// <summary>Hides the line now, as when the panel is shown again.</summary>
    public void Hide()
    {
        _gone.Stop();
        AppWindow.Hide();
    }
}
