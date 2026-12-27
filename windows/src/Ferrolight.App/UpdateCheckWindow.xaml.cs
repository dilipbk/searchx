using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.System;

namespace Ferrolight.App;

/// <summary>
/// "Check for updates" (ADR 0006): what GitHub's answer means, as the core read
/// it, in the Mac's words (<see cref="UpdateCheckText"/>). A newer version is only
/// offered as a link to its release page; nothing is downloaded or installed.
/// Enter is the primary button and Esc closes it.
/// </summary>
public sealed partial class UpdateCheckWindow : Window
{
    private readonly ProgressRing _progress = new() { IsActive = true, Width = 24, Height = 24, HorizontalAlignment = HorizontalAlignment.Left };
    private readonly TextBlock _title = Ui.Title("", 18);
    private readonly TextBlock _detail = Ui.Words("", secondary: true);
    private readonly Button _secondary = new() { MinWidth = 96 };
    private readonly Button _primary = new() { MinWidth = 96, Style = (Style)Application.Current.Resources["AccentButtonStyle"] };
    private UpdateCheckScreen _screen = UpdateCheckText.Checking;

    public UpdateCheckWindow()
    {
        InitializeComponent();
        Ui.Place(this, "Ferrolight Updates", 460, 240);
        _secondary.Click += (_, _) => Close();
        _primary.Click += (_, _) => Primary();
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, HorizontalAlignment = HorizontalAlignment.Right, Children = { _secondary, _primary } };
        var layout = new Grid { Padding = new Thickness(24, 20, 24, 20), RowSpacing = 10 };
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        layout.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        var heading = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 12, Children = { _progress, _title } };
        Grid.SetRow(_detail, 1);
        Grid.SetRow(buttons, 3);
        layout.Children.Add(heading);
        layout.Children.Add(_detail);
        layout.Children.Add(buttons);
        Grid.SetRow(layout, 1);
        Root.Children.Add(layout);
        Root.PreviewKeyDown += OnPreviewKeyDown;
        Show(UpdateCheckText.Checking);
    }

    /// <summary>The root of the window's contents, which the snapshot mode renders.</summary>
    public FrameworkElement Contents => Root;

    /// <summary>"Try again" was chosen.</summary>
    public event Action? TryAgain;

    /// <summary>"Open release page" was chosen, with its https page.</summary>
    public event Action<string>? OpenPage;

    /// <summary>What the window shows now; for the checks.</summary>
    internal UpdateCheckScreen Screen => _screen;

    /// <summary>Shows <paramref name="screen"/>, in the theme <paramref name="theme"/> names.</summary>
    public void Show(UpdateCheckScreen screen, string theme = "system")
    {
        _screen = screen;
        Ui.UseTheme(this, theme);
        _progress.Visibility = ReferenceEquals(screen, UpdateCheckText.Checking) ? Visibility.Visible : Visibility.Collapsed;
        _progress.IsActive = _progress.Visibility == Visibility.Visible;
        _title.Text = screen.Title;
        _detail.Text = screen.Detail;
        _secondary.Content = screen.Secondary ?? "";
        _secondary.Visibility = screen.Secondary is null ? Visibility.Collapsed : Visibility.Visible;
        _primary.Content = screen.Primary;
        _primary.Focus(FocusState.Programmatic);
    }

    private void Primary()
    {
        switch (_screen.PrimaryAction)
        {
            case UpdateAction.OpenPage when _screen.Page is string page:
                OpenPage?.Invoke(page);
                Close();
                break;
            case UpdateAction.TryAgain:
                TryAgain?.Invoke();
                break;
            default:
                Close();
                break;
        }
    }

    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Escape)
        {
            Close();
            e.Handled = true;
        }
    }
}
