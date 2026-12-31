using System.Runtime.InteropServices.WindowsRuntime;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI;
using Microsoft.UI.Input;
using Microsoft.UI.Windowing;
using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics;
using Windows.Graphics.Imaging;
using Windows.System;
using Windows.UI.ViewManagement;

namespace Ferrolight.App;

/// <summary>
/// What the settings, setup and update windows share: their words' styles, the
/// theme chosen in settings, their size and place, and the modifier keys held.
/// They are built in code, as the panel's rows are, from Windows' own theme
/// resources, which follow light, dark and contrast themes.
/// </summary>
internal static class Ui
{
    /// <summary>The modifier keys held as the key being handled was pressed.</summary>
    public static Modifiers Held() =>
        (IsDown(VirtualKey.Control) ? Modifiers.Control : Modifiers.None)
        | (IsDown(VirtualKey.Shift) ? Modifiers.Shift : Modifiers.None)
        | (IsDown(VirtualKey.Menu) ? Modifiers.Alt : Modifiers.None)
        | (IsDown(VirtualKey.LeftWindows) || IsDown(VirtualKey.RightWindows) ? Modifiers.Windows : Modifiers.None);

    private static bool IsDown(VirtualKey key) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(global::Windows.UI.Core.CoreVirtualKeyStates.Down);

    /// <summary>The theme general.theme names, for a window's root: as Windows is set for "system".</summary>
    public static ElementTheme Theme(string theme) => theme switch
    {
        "light" => ElementTheme.Light,
        "dark" => ElementTheme.Dark,
        _ => ElementTheme.Default,
    };

    /// <summary>Draws <paramref name="window"/> in the theme general.theme names; the buttons in its title bar follow (<see cref="Place"/>).</summary>
    public static void UseTheme(Window window, string theme) => ((FrameworkElement)window.Content).RequestedTheme = Theme(theme);

    /// <summary><paramref name="image"/> as XAML draws a picture.</summary>
    public static ImageSource Source(IconImage image)
    {
        var bitmap = SoftwareBitmap.CreateCopyFromBuffer(image.Bgra.AsBuffer(), BitmapPixelFormat.Bgra8, image.Width, image.Height, BitmapAlphaMode.Premultiplied);
        var source = new SoftwareBitmapSource();
        _ = source.SetBitmapAsync(bitmap);
        return source;
    }

    /// <summary>A brush from Windows' theme resources.</summary>
    public static Brush Brush(string key) => (Brush)Application.Current.Resources[key];

    /// <summary>A page's or section's title.</summary>
    public static TextBlock Title(string text, double size = 20) => new()
    {
        Text = text,
        FontSize = size,
        FontWeight = FontWeights.SemiBold,
        TextWrapping = TextWrapping.Wrap,
    };

    /// <summary>Words, wrapped, quieter when <paramref name="secondary"/>.</summary>
    public static TextBlock Words(string text, bool secondary = false, double size = 14) => new()
    {
        Text = text,
        FontSize = size,
        TextWrapping = TextWrapping.Wrap,
        Foreground = Brush(secondary ? "TextFillColorSecondaryBrush" : "TextFillColorPrimaryBrush"),
    };

    /// <summary>Why something could not be done, in Windows' colour for it.</summary>
    public static TextBlock Problem(string text) => new()
    {
        Text = text,
        FontSize = 12,
        TextWrapping = TextWrapping.Wrap,
        Foreground = Brush("SystemFillColorCriticalBrush"),
    };

    /// <summary>Something to know that stops nothing, in Windows' colour for it, after a warning sign.</summary>
    public static TextBlock Caution(string text)
    {
        var words = Problem(text);
        words.Foreground = Brush("SystemFillColorCautionBrush");
        words.Text = "";
        words.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = Glyphs.Failure + " ", FontFamily = (FontFamily)Application.Current.Resources["SymbolThemeFontFamily"] });
        words.Inlines.Add(new Microsoft.UI.Xaml.Documents.Run { Text = text });
        Microsoft.UI.Xaml.Automation.AutomationProperties.SetName(words, text);
        return words;
    }

    /// <summary>
    /// Sets up <paramref name="window"/> as an ordinary window of its own, titled
    /// <paramref name="title"/>: not resizable, <paramref name="width"/> by
    /// <paramref name="height"/> at the scale of the monitor the pointer is on, in
    /// the middle of that monitor's work area. It is in the taskbar while open, as
    /// a window the person works in, with Ferrolight's icon. Behind it all is Mica
    /// (ADR 0010), through the title bar too, which is therefore the first row of the
    /// window's grid; what the window shows goes in its second. Windows draws a plain
    /// background in Mica's place where a person has turned transparency off.
    /// </summary>
    public static void Place(Window window, string title, int width, int height)
    {
        window.AppWindow.Title = title;
        var presenter = OverlappedPresenter.Create();
        presenter.IsResizable = false;
        presenter.IsMaximizable = false;
        presenter.IsMinimizable = true;
        window.AppWindow.SetPresenter(presenter);
        var (area, scale) = Monitors.UnderPointer();
        window.SystemBackdrop = new MicaBackdrop();
        window.ExtendsContentIntoTitleBar = true;
        // Not a stop for Tab: it has nothing to press, and would have the keyboard as the window opens.
        var titleBar = new TitleBar { Title = title, IsTabStop = false };
        if (AppIcon.FromFile(App.ExePath, (int)(16 * scale)) is { } icon)
        {
            titleBar.IconSource = new ImageIconSource { ImageSource = Source(icon) };
        }
        var root = (Grid)window.Content;
        root.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        root.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        root.Children.Add(titleBar);
        // Tab past the last control goes round inside the window: leaving it and coming back in, it would go to a
        // group's first choice rather than the one chosen.
        root.TabFocusNavigation = KeyboardNavigationMode.Cycle;
        ShowKeyboardInHeat(root);
        window.SetTitleBar(titleBar);
        // Windows draws the title bar's buttons, for the theme the window is drawn in, whatever Windows' own is.
        void ThemeButtons() => window.AppWindow.TitleBar.PreferredTheme =
            root.ActualTheme == ElementTheme.Dark ? TitleBarTheme.Dark : TitleBarTheme.Light;
        root.Loaded += (_, _) => ThemeButtons();
        root.ActualThemeChanged += (_, _) => ThemeButtons();
        var size = new SizeInt32((int)(width * scale), (int)(height * scale));
        window.AppWindow.Resize(size);
        window.AppWindow.Move(new PointInt32(area.X + (area.Width - size.Width) / 2, area.Y + (area.Height - size.Height) / 2));
        // Ferrolight's icon in the taskbar and Alt+Tab (#156).
        if (!AppIcon.SetOn(Handle(window)))
        {
            Log.Error($"the {title} window could not be given Ferrolight's icon.");
        }
    }

    /// <summary>
    /// Draws the ring around what has the keyboard in Heat, everywhere under <paramref name="root"/>; a contrast
    /// theme keeps the system's (rule I6). The brush is given to each control as it takes the keyboard, as WinUI
    /// reads its default from its own resources, never the app's. A closed list draws a ring of its own (ListRing.xaml).
    /// </summary>
    private static void ShowKeyboardInHeat(Grid root)
    {
        var light = new SolidColorBrush(TokenResources.Colour(Tokens.Color.Heat.Light, 1));
        var dark = new SolidColorBrush(TokenResources.Colour(Tokens.Color.Heat.Dark, 1));
        root.Resources.MergedDictionaries.Add(new ResourceDictionary { Source = new Uri("ms-appx:///ListRing.xaml") });
        root.GettingFocus += (_, args) =>
        {
            if (args.NewFocusedElement is not FrameworkElement control)
            {
                return;
            }
            if (new AccessibilitySettings().HighContrast)
            {
                control.ClearValue(FrameworkElement.FocusVisualPrimaryBrushProperty);
            }
            else
            {
                control.FocusVisualPrimaryBrush = control.ActualTheme == ElementTheme.Dark ? dark : light;
            }
        };
    }

    /// <summary>Sizes the window so that its client area is <paramref name="width"/> by <paramref name="height"/> pixels.</summary>
    public static void SetClientSize(Window window, int width, int height)
    {
        var client = WindowStyle.ClientArea(Handle(window));
        var outer = window.AppWindow.Size;
        window.AppWindow.Resize(new SizeInt32(outer.Width + width - client.Width, outer.Height + height - client.Height));
    }

    /// <summary>Moves the window so that its client area's top left is at (<paramref name="x"/>, <paramref name="y"/>).</summary>
    public static void MoveClientTo(Window window, int x, int y)
    {
        var client = WindowStyle.ClientArea(Handle(window));
        var position = window.AppWindow.Position;
        window.AppWindow.Move(new PointInt32(x - (client.X - position.X), y - (client.Y - position.Y)));
    }

    /// <summary>The window's handle, as Windows' folder picker and message boxes take it.</summary>
    public static nint Handle(Window window) => Win32Interop.GetWindowFromWindowId(window.AppWindow.Id);
}
