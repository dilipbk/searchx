using Ferrolight.Core;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;
using Windows.System;

namespace Ferrolight.App;

/// <summary>
/// The panel's window: made once and kept hidden, so it shows at once. It has
/// no taskbar button and no Alt+Tab entry, stays on top, shows on the monitor
/// the pointer is on, and hides on Esc or when clicked away. It draws what the
/// SearchModel holds and hands it every key; it decides nothing itself.
/// </summary>
public sealed partial class PanelWindow : Window
{
    private readonly SearchModel _model;
    private double _scale = 1.0;
    private bool _syncingText;

    public PanelWindow(SearchModel model)
    {
        InitializeComponent();
        _model = model;
        _model.Changed += Render;
        Handle = Win32Interop.GetWindowFromWindowId(AppWindow.Id);

        AppWindow.Title = "Ferrolight";
        var presenter = OverlappedPresenter.Create();
        presenter.IsResizable = false;
        presenter.IsMaximizable = false;
        presenter.IsMinimizable = false;
        presenter.IsAlwaysOnTop = true;
        // A thin border and no title bar keep Windows 11's rounded corners and shadow.
        presenter.SetBorderAndTitleBar(true, false);
        AppWindow.SetPresenter(presenter);
        AppWindow.IsShownInSwitchers = false;
        WindowStyle.MakeToolWindow(Handle);
        SystemBackdrop = new DesktopAcrylicBackdrop();

        Activated += OnActivated;
        // Alt+F4 hides the panel; quitting is in the notification-area menu.
        AppWindow.Closing += (_, args) =>
        {
            if (!AllowsClosing)
            {
                args.Cancel = true;
                HidePanel();
            }
        };
        Render();
    }

    /// <summary>The window's handle.</summary>
    public nint Handle { get; }

    /// <summary>Whether the panel is on screen.</summary>
    public bool IsShown => AppWindow.IsVisible;

    /// <summary>Whether clicking away hides the panel: off while it is being checked or rendered to pictures.</summary>
    public bool HidesWhenDeactivated { get; set; } = true;

    /// <summary>Set when the app quits, so closing the window is not turned into hiding it.</summary>
    public bool AllowsClosing { get; set; }

    /// <summary>The root of the panel's contents, which the snapshot mode renders.</summary>
    public FrameworkElement Contents => Root;

    /// <summary>The hotkey or the notification-area icon: shows the panel if hidden, hides it if shown.</summary>
    public void Toggle()
    {
        if (IsShown)
        {
            HidePanel();
        }
        else
        {
            ShowPanel();
        }
    }

    /// <summary>Shows the panel on the monitor the pointer is on, with the keyboard in its search field.</summary>
    public void ShowPanel()
    {
        _model.PanelShowing(DateTimeOffset.Now);
        var (workArea, scale) = Monitors.UnderPointer();
        ShowAt(workArea, scale);
    }

    /// <summary>Shows the panel placed for the monitor work area <paramref name="workArea"/> at <paramref name="scale"/>.</summary>
    public void ShowAt(PixelRect workArea, double scale)
    {
        _scale = scale;
        var place = PanelLayout.Place(workArea, scale, _model.Results.Count);
        // The layout is the panel as seen: its client area. The window's outer
        // rectangle adds invisible resize borders, so the window is sized by its
        // client area and moved so that the client area lands on the layout.
        SetClientSize(place.Width, place.Height);
        var client = WindowStyle.ClientArea(Handle);
        var position = AppWindow.Position;
        AppWindow.Move(new PointInt32(place.X - (client.X - position.X), place.Y - (client.Y - position.Y)));
        AppWindow.Show(true);
        Activate();
        WindowStyle.BringToFront(Handle);
        SearchBox.Focus(FocusState.Programmatic);
        SearchBox.SelectAll();
    }

    /// <summary>Hides the panel, keeping it ready to show again.</summary>
    public void HidePanel()
    {
        if (IsShown)
        {
            AppWindow.Hide();
            _model.PanelHidden(DateTimeOffset.Now);
        }
    }

    /// <summary>
    /// Makes the client area, the panel as seen, <paramref name="width"/> by
    /// <paramref name="height"/> physical pixels. The outer window is resized by
    /// the difference Windows itself reports, rather than by AppWindow.ResizeClient,
    /// which counts a title bar this window does not have.
    /// </summary>
    private void SetClientSize(int width, int height)
    {
        var client = ClientArea;
        var outer = AppWindow.Size;
        AppWindow.Resize(new SizeInt32(outer.Width + width - client.Width, outer.Height + height - client.Height));
    }

    /// <summary>A solid background in place of the acrylic, for pictures that are the same on every machine.</summary>
    public void UseSolidBackground()
    {
        SystemBackdrop = null;
        Root.Background = (Brush)Application.Current.Resources["SolidBackgroundFillColorBaseBrush"];
    }

    /// <summary>The acrylic backdrop, as the panel normally has.</summary>
    public void UseAcrylic()
    {
        Root.Background = null;
        SystemBackdrop = new DesktopAcrylicBackdrop();
    }

    /// <summary>Where the panel is on screen as seen, without the window's invisible borders.</summary>
    public PixelRect ClientArea => WindowStyle.ClientArea(Handle);

    /// <summary>The panel's height, in physical pixels, for the Results it lists now.</summary>
    public int ExpectedHeight => (int)Math.Round(PanelLayout.Height(_model.Results.Count) * _scale);

    private void Render()
    {
        if (SearchBox.Text != _model.Query)
        {
            _syncingText = true;
            SearchBox.Text = _model.Query;
            SearchBox.SelectionStart = SearchBox.Text.Length;
            _syncingText = false;
        }

        Rows.Children.Clear();
        for (var i = 0; i < _model.Results.Count; i++)
        {
            Rows.Children.Add(Row(_model.Results[i], i, i == _model.SelectedIndex));
        }
        var listed = _model.Results.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        Separator.Visibility = listed;
        Scroller.Visibility = listed;

        if (IsShown)
        {
            // Grows or shrinks downwards: the top stays where it is.
            SetClientSize(ClientArea.Width, ExpectedHeight);
        }
        if (_model.SelectedIndex is int selected && Rows.Children[selected] is FrameworkElement row)
        {
            row.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
        }
    }

    private Grid Row(Result result, int index, bool selected)
    {
        var resources = Application.Current.Resources;
        var row = new Grid
        {
            Height = PanelLayout.RowHeight,
            Padding = new Thickness(10, 0, 10, 0),
            ColumnSpacing = 12,
            CornerRadius = new CornerRadius(6),
            Background = selected ? (Brush)resources["SubtleFillColorSecondaryBrush"] : new SolidColorBrush(Colors.Transparent),
        };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        var icon = new FontIcon { Glyph = Glyphs.For(result.Kind), FontSize = 20, Width = 28, Height = 28 };
        var name = new TextBlock
        {
            Text = result.Name,
            FontSize = 15,
            VerticalAlignment = VerticalAlignment.Center,
            TextTrimming = TextTrimming.CharacterEllipsis,
            TextWrapping = TextWrapping.NoWrap,
        };
        var label = new Border
        {
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(8, 2, 8, 2),
            VerticalAlignment = VerticalAlignment.Center,
            Background = (Brush)resources["ControlFillColorSecondaryBrush"],
            Child = new TextBlock
            {
                Text = KindLabel.For(result.Kind),
                FontSize = 12,
                Foreground = (Brush)resources["TextFillColorSecondaryBrush"],
            },
        };
        Grid.SetColumn(name, 1);
        Grid.SetColumn(label, 2);
        row.Children.Add(icon);
        row.Children.Add(name);
        row.Children.Add(label);

        row.PointerEntered += (_, _) => _model.Select(index);
        row.Tapped += (_, _) => _model.Activate(index);
        return row;
    }

    private void OnTextChanged(object sender, TextChangedEventArgs e)
    {
        if (!_syncingText)
        {
            _model.Edit(SearchBox.Text);
        }
    }

    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        switch (e.Key)
        {
            case VirtualKey.Down:
                _model.SelectNext();
                break;
            case VirtualKey.Up:
                _model.SelectPrevious();
                break;
            case VirtualKey.Enter:
                _model.OpenSelection();
                break;
            case VirtualKey.Escape:
                _model.Cancel();
                break;
            default:
                return;
        }
        e.Handled = true;
    }

    private void OnActivated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState == WindowActivationState.Deactivated && HidesWhenDeactivated)
        {
            HidePanel();
        }
    }
}
