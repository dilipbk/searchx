using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.System;
using Windows.UI.ViewManagement;
using Path = Microsoft.UI.Xaml.Shapes.Path;

namespace Ferrolight.App;

/// <summary>
/// First-run setup (#57): a welcome (#157), then the hotkey, what is indexed, clipboard history, start at
/// login, then how to try it, one to a page with Back and Continue, as the Mac's.
/// It draws what <see cref="SetupModel"/> holds and hands it every choice; the core
/// keeps every answer and records when setup is finished (ADR 0004). Closed
/// midway, setup stays due, and the notification-area menu offers to continue it.
/// </summary>
public sealed partial class SetupWindow : Window
{
    /// <summary>The welcome page's icon and wordmark, as wide as the Mac's.</summary>
    private const double WelcomeIconSide = 112, WordmarkWidth = 260;

    private readonly SetupModel _model;
    private readonly Func<nint, string, string?> _pickFolder;
    private readonly StackPanel _page = new() { Spacing = 14 };
    private readonly TextBlock _dots = Ui.Words("", secondary: true);
    private readonly Button _back = new() { Content = "Back", MinWidth = 96 };
    private readonly Button _next = new() { MinWidth = 96, Style = (Style)Application.Current.Resources["AccentButtonStyle"] };
    private Button? _otherKeys;
    /// <summary>The page's first choice, which has the keyboard while Continue waits for an answer.</summary>
    private Control? _answer;
    private bool _setting;
    /// <summary>Whether Tab was pressed since the page was shown, so the keyboard is where a person put it.</summary>
    private bool _tabbed;
    private SetupPage? _drawn;

    /// <summary>Setup over <paramref name="model"/>; <paramref name="pickFolder"/> shows Windows' folder picker over the window with the title given.</summary>
    public SetupWindow(SetupModel model, Func<nint, string, string?> pickFolder)
    {
        InitializeComponent();
        _model = model;
        _pickFolder = pickFolder;
        Ui.Place(this, "Set Up Ferrolight", 560, 540);
        _back.Click += (_, _) => _model.GoBack();
        _next.Click += (_, _) => Next();
        var footer = new Grid { ColumnSpacing = 8 };
        footer.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        footer.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        footer.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        _dots.VerticalAlignment = VerticalAlignment.Center;
        AutomationProperties.SetAccessibilityView(_dots, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        Grid.SetColumn(_back, 1);
        Grid.SetColumn(_next, 2);
        footer.Children.Add(_dots);
        footer.Children.Add(_back);
        footer.Children.Add(_next);
        var layout = new Grid { Padding = new Thickness(32, 28, 32, 20), RowSpacing = 16 };
        layout.RowDefinitions.Add(new RowDefinition { Height = new GridLength(1, GridUnitType.Star) });
        layout.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        Grid.SetRow(footer, 1);
        layout.Children.Add(new ScrollViewer { Content = _page });
        layout.Children.Add(footer);
        Grid.SetRow(layout, 1);
        Root.Children.Add(layout);
        Root.PreviewKeyDown += OnPreviewKeyDown;
        _page.GettingFocus += OnGettingFocus;
        _model.Changed += Render;
        Closed += (_, _) =>
        {
            _model.Changed -= Render;
            _model.Settings.CancelRecordingHotKey();
        };
        Render();
    }

    /// <summary>The root of the window's contents, which the snapshot mode renders.</summary>
    public FrameworkElement Contents => Root;

    /// <summary>Asked to be closed: on Done, or by the person midway.</summary>
    public event Action? Finished;

    /// <summary>What has the keyboard, how it got it, and whether Continue can be pressed; for the self-check's report.</summary>
    internal string KeyboardDescribed => (Root.XamlRoot is XamlRoot root && FocusManager.GetFocusedElement(root) is Control control
        ? $"{control.GetType().Name} \"{(control as ContentControl)?.Content}\" ({control.FocusState})"
        : "nothing") + $", Continue {(_next.IsEnabled ? "on" : "off")}";

    /// <summary>The words shown on the page, in order; for the checks.</summary>
    internal IReadOnlyList<string> WordsShown =>
        _page.Children.OfType<TextBlock>().Select(text => text.Text.Replace("\u2060", "", StringComparison.Ordinal)).ToArray();

    /// <summary>What Narrator reads of the welcome page's wordmark; null on another page.</summary>
    internal string? WordmarkSpoken => _page.Children.OfType<Viewbox>().FirstOrDefault()?.Child is Canvas wordmark
        ? Microsoft.UI.Xaml.Automation.Peers.FrameworkElementAutomationPeer.CreatePeerForElement(wordmark)?.GetName()
        : null;

    private void Next()
    {
        if (_model.Page == SetupPage.Done)
        {
            Finished?.Invoke();
            return;
        }
        _model.GoForward();
    }

    private void Render()
    {
        _setting = true;
        try
        {
            Ui.UseTheme(this, _model.Settings.Settings.Theme);
            var pageChanged = _drawn != _model.Page;
            if (pageChanged)
            {
                _tabbed = false;
            }
            _drawn = _model.Page;
            // The page is drawn anew, so a choice on it that had the keyboard is gone with it.
            // No XamlRoot yet as the window is first drawn, before it is shown.
            var focusWasOn = Root.XamlRoot is XamlRoot root ? PlaceOnPage(FocusManager.GetFocusedElement(root) as DependencyObject) : -1;
            _page.Children.Clear();
            _page.VerticalAlignment = _model.Page == SetupPage.Welcome ? VerticalAlignment.Center : VerticalAlignment.Stretch;
            _otherKeys = null;
            _answer = null;
            switch (_model.Page)
            {
                case SetupPage.Welcome:
                    WelcomePage();
                    break;
                case SetupPage.Hotkey:
                    HotkeyPage();
                    break;
                case SetupPage.Files:
                    FilesPage();
                    break;
                case SetupPage.Clipboard:
                    ClipboardPage();
                    break;
                case SetupPage.StartAtLogin:
                    StartAtLoginPage();
                    break;
                default:
                    DonePage();
                    break;
            }
            _dots.Text = string.Join(" ", _model.Pages.Select((_, i) => i == _model.PageIndex ? "●" : "○"));
            _back.Visibility = _model.CanGoBack && _model.Page != SetupPage.Done ? Visibility.Visible : Visibility.Collapsed;
            _next.Content = _model.Page == SetupPage.Done ? "Done" : "Continue";
            _next.IsEnabled = _model.CanContinue;
            if (_model.Settings.IsRecordingHotKey)
            {
                _otherKeys?.Focus(FocusState.Programmatic);
            }
            else if (!pageChanged && focusWasOn >= 0 && _page.Children.ElementAtOrDefault(focusWasOn) is RadioButtons or ComboBox)
            {
                // A choice made from the keyboard leaves it there, so the arrows go on through the choices; Enter still continues.
                FocusOnceDrawn(focusWasOn);
            }
            else if (pageChanged || focusWasOn >= 0)
            {
                // Enter chooses Continue, as the default button; while Continue waits for an
                // answer, the first choice has the keyboard rather than Back, which Enter would press.
                if (_next.IsEnabled)
                {
                    _next.Focus(FocusState.Programmatic);
                }
                else if (_answer is Control answer)
                {
                    FocusOnceDrawn(_page.Children.IndexOf(answer));
                }
            }
        }
        finally
        {
            _setting = false;
        }
    }

    /// <summary>Keys such as Win+Alt+Space, never wrapped at their "+".</summary>
    private static string Unbroken(string keys) => keys.Replace("+", "\u2060+\u2060", StringComparison.Ordinal);

    /// <summary>Which of the page's elements, counting from 0, holds <paramref name="element"/>; -1 when none does, as in the footer.</summary>
    private int PlaceOnPage(DependencyObject? element)
    {
        // An item of an open list is drawn over the window, outside the page its list is on.
        for (var at = element is ComboBoxItem item ? ItemsControl.ItemsControlFromItemContainer(item) : element; at is not null; at = VisualTreeHelper.GetParent(at))
        {
            if (at is UIElement child && _page.Children.IndexOf(child) is >= 0 and var place)
            {
                return place;
            }
        }
        return -1;
    }

    /// <summary>
    /// Gives the keyboard to the page's element at <paramref name="place"/>, before anything else is handled: until it
    /// has it, the keyboard is with Back, which a quick Enter or Space would press. Should its choices not be made yet,
    /// it is given it as soon as they are: by its place, as one answer can have the page drawn more than once before then.
    /// </summary>
    private void FocusOnceDrawn(int place)
    {
        if (GiveKeyboard(place))
        {
            return;
        }
        var page = _drawn;
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
        {
            if (_drawn == page)
            {
                GiveKeyboard(place);
            }
        });
    }

    /// <summary>
    /// Lays the page out and gives the keyboard to its element at <paramref name="place"/>, of a group to the choice made;
    /// whether it could. With nothing chosen yet, RadioButtons gives it to no choice, so the first is given it, without choosing it.
    /// </summary>
    private bool GiveKeyboard(int place)
    {
        _page.UpdateLayout();
        return (_page.Children.ElementAtOrDefault(place) is RadioButtons choices
            ? choices.ContainerFromIndex(Math.Max(0, choices.SelectedIndex)) as Control
            : _page.Children.ElementAtOrDefault(place) as Control)?.Focus(FocusState.Programmatic) == true;
    }

    /// <summary>
    /// Tab and Shift+Tab enter a group at the choice made. RadioButtons sees to it itself, but only once it has loaded,
    /// a while after the page is drawn anew on a slow computer; until then Tab would go to its first choice and
    /// Shift+Tab to its last.
    /// </summary>
    private void OnGettingFocus(UIElement sender, GettingFocusEventArgs e)
    {
        var place = PlaceOnPage(e.NewFocusedElement);
        if (e.InputDevice == FocusInputDeviceKind.Keyboard && place != PlaceOnPage(e.OldFocusedElement)
            && _page.Children.ElementAtOrDefault(place) is RadioButtons { SelectedIndex: >= 0 } choices
            && choices.ContainerFromIndex(choices.SelectedIndex) is { } choice)
        {
            e.TrySetNewFocusedElement(choice);
        }
    }

    /// <summary>
    /// Makes a choice once its control is done with the key or click that made it. Every choice draws the page anew,
    /// and a control taken off the page while it is still handling an arrow ends the app.
    /// </summary>
    private void Choose(Action choice) => DispatcherQueue.TryEnqueue(() => choice());

    private void Add(params UIElement[] elements)
    {
        foreach (var element in elements)
        {
            _page.Children.Add(element);
        }
    }

    /// <summary>The icon, the wordmark and one sentence, in the Mac's words (ADR 0010).</summary>
    private void WelcomePage()
    {
        var icon = new Image { Width = WelcomeIconSide, Height = WelcomeIconSide, HorizontalAlignment = HorizontalAlignment.Center };
        if (AppIcon.FromFile(App.ExePath, (int)(WelcomeIconSide * Monitors.UnderPointer().Scale)) is { } own)
        {
            icon.Source = Ui.Source(own);
        }
        AutomationProperties.SetAccessibilityView(icon, Microsoft.UI.Xaml.Automation.Peers.AccessibilityView.Raw);
        // Under a contrast theme the wordmark is in its text colour, as everything there is.
        var contrast = new AccessibilitySettings().HighContrast ? Ui.Brush("TextFillColorPrimaryBrush") : null;
        var wordmark = new Canvas
        {
            Width = WordmarkDrawing.Width,
            Height = WordmarkDrawing.Height,
            Children =
            {
                new Path { Data = PanelWindow.GeometryOf(WordmarkDrawing.Letters), Fill = contrast ?? PanelWindow.Gradient(new(0, 0), new(1, 0), PanelWindow.Ember, PanelWindow.Molten) },
                new Path { Data = PanelWindow.GeometryOf(WordmarkDrawing.Droplet), Fill = contrast ?? new SolidColorBrush(PanelWindow.Molten) },
            },
        };
        AutomationProperties.SetName(wordmark, "Ferrolight");
        AutomationProperties.SetHeadingLevel(wordmark, Microsoft.UI.Xaml.Automation.Peers.AutomationHeadingLevel.Level1);
        var sentence = Ui.Words("Find apps, files and answers as you type, without leaving the keyboard.", size: Tokens.Font.Welcome);
        sentence.TextAlignment = TextAlignment.Center;
        sentence.MaxWidth = 400;
        Add(icon, new Viewbox { Child = wordmark, Width = WordmarkWidth }, sentence);
    }

    private void HotkeyPage()
    {
        Add(Ui.Title("Choose the keys that show Ferrolight"),
            Ui.Words("Press them anywhere to search your apps, files and more. Press them again, or Esc, to hide it.", secondary: true));
        var choices = new RadioButtons();
        foreach (var keys in HotKeyChoice.Offered)
        {
            choices.Items.Add(keys);
        }
        var offered = Array.FindIndex(HotKeyChoice.Offered, keys => HotKeyKeys.Same(keys, _model.HotKey));
        choices.Items.Add(offered < 0 ? $"Other keys: {_model.HotKey}" : "Other keys");
        choices.SelectedIndex = _model.Settings.IsRecordingHotKey ? HotKeyChoice.Offered.Length : offered < 0 ? HotKeyChoice.Offered.Length : offered;
        AutomationProperties.SetName(choices, "Hotkey");
        choices.SelectionChanged += (_, _) =>
        {
            // RadioButtons says what was selected after the page is drawn as well, so only a change from what is chosen counts.
            if (_setting || choices.SelectedIndex < 0)
            {
                return;
            }
            var recording = _model.Settings.IsRecordingHotKey;
            var chosen = Array.FindIndex(HotKeyChoice.Offered, keys => HotKeyKeys.Same(keys, _model.HotKey));
            if (choices.SelectedIndex < HotKeyChoice.Offered.Length)
            {
                if (recording || choices.SelectedIndex != chosen)
                {
                    var keys = HotKeyChoice.Offered[choices.SelectedIndex];
                    Choose(() => _model.ChooseHotKey(keys));
                }
            }
            else if (!recording && chosen >= 0)
            {
                Choose(_model.StartRecordingHotKey);
            }
        };
        Add(choices);
        // Why the keys cannot be used is said under the choices, before anything else, so it is seen.
        if (_model.Settings.Notice is { Key: SettingKeys.Hotkey } notice)
        {
            Add(Ui.Problem(SettingsModel.Sentence(notice.Text)));
        }
        else if (_model.HotKeyProblem is string problem)
        {
            Add(Ui.Problem(problem));
        }
        _otherKeys = new Button { Content = _model.Settings.IsRecordingHotKey ? "Type the new hotkey…" : "Press other keys…" };
        _otherKeys.Click += (_, _) => _model.StartRecordingHotKey();
        Add(_otherKeys);
        if (_model.Settings.IsRecordingHotKey)
        {
            Add(Ui.Words("Press the keys you want. Esc cancels.", secondary: true, size: 12));
        }
    }

    private void FilesPage()
    {
        var change = new Button { Content = "Change…" };
        change.Click += (_, _) =>
        {
            if (_pickFolder(Ui.Handle(this), "Choose the folder whose files Ferrolight finds") is string path)
            {
                _model.ChooseFolder(path);
            }
        };
        Add(Ui.Title("Find your files by name"),
            Ui.Words(_model.FilesLine),
            Ui.Words("It reads names only, keeps them on this PC, and sends nothing anywhere. More folders, and folders to leave out, are in Settings.", secondary: true),
            change);
    }

    private void ClipboardPage()
    {
        Add(Ui.Title("Keep a history of what you copy?"),
            Ui.Words($"Text, images and files you copy are kept, encrypted, on this PC only, and {Unbroken(_model.HotKey)} then /clipboard finds them. Passwords that password managers mark are never kept.", secondary: true));
        var choices = new RadioButtons();
        choices.Items.Add("Keep clipboard history");
        choices.Items.Add("Don't keep a history");
        choices.SelectedIndex = _model.Settings.Settings.KeepClipboardHistory switch { true => 0, false => 1, null => -1 };
        AutomationProperties.SetName(choices, "Clipboard history");
        choices.SelectionChanged += (_, _) =>
        {
            // Also said after the page is drawn: only a change from the answer counts.
            if (!_setting && choices.SelectedIndex >= 0 && _model.Settings.Settings.KeepClipboardHistory != (choices.SelectedIndex == 0))
            {
                var keeps = choices.SelectedIndex == 0;
                Choose(() => _model.SetKeepClipboardHistory(keeps));
            }
        };
        Add(choices);
        _answer = choices;
        if (_model.Settings.Settings.KeepClipboardHistory == true)
        {
            var days = new ComboBox { Header = "Keep entries for", MinWidth = 180 };
            foreach (var keep in SettingsWindow.KeepDays)
            {
                days.Items.Add(new ComboBoxItem { Content = keep == 1 ? "1 day" : $"{keep} days", Tag = keep });
            }
            days.SelectedIndex = Array.IndexOf(SettingsWindow.KeepDays, _model.Settings.Settings.ClipboardKeepDays);
            days.SelectionChanged += (_, _) =>
            {
                if (!_setting && days.SelectedItem is ComboBoxItem { Tag: uint keep } && keep != _model.Settings.Settings.ClipboardKeepDays)
                {
                    Choose(() => _model.SetClipboardKeepDays(keep));
                }
            };
            var hotkey = new HotKeyRecorder(_model.Settings, SettingKeys.ClipboardHotkey, "Clipboard hotkey");
            _otherKeys = hotkey.Button;
            Add(days, Ui.Words("Keys that show it at once, if you want them"), hotkey.View);
        }
        Add(Ui.Words("Either way, you can change it later in Settings.", secondary: true, size: 12));
    }

    private void StartAtLoginPage()
    {
        Add(Ui.Title("Start Ferrolight when you sign in?"),
            Ui.Words("Ferrolight waits in the notification area, ready for its keys, using nothing while hidden.", secondary: true));
        var choices = new RadioButtons();
        choices.Items.Add("Start when I sign in");
        choices.Items.Add("Only when I open it");
        choices.SelectedIndex = _model.Settings.Settings.StartAtLogin ? 0 : 1;
        AutomationProperties.SetName(choices, "Start at sign-in");
        choices.SelectionChanged += (_, _) =>
        {
            if (!_setting && choices.SelectedIndex >= 0 && _model.Settings.Settings.StartAtLogin != (choices.SelectedIndex == 0))
            {
                var starts = choices.SelectedIndex == 0;
                Choose(() => _model.SetStartAtLogin(starts));
            }
        };
        Add(choices);
    }

    private void DonePage()
    {
        Add(Ui.Title("Ferrolight is ready"),
            Ui.Words(_model.TryItText.Replace(_model.HotKey, Unbroken(_model.HotKey), StringComparison.Ordinal), size: 16),
            Ui.Words("Everything you chose here can be changed in Settings, from Ferrolight's icon in the notification area.", secondary: true));
    }

    /// <summary>While the hotkey is recorded, every key pressed goes to it; otherwise Enter continues, as the default button.</summary>
    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.KeyStatus.WasKeyDown)
        {
            return;
        }
        if (_model.Settings.IsRecordingHotKey)
        {
            _model.Settings.RecordHotKey((int)e.Key, Ui.Held());
            e.Handled = true;
        }
        else if (e.Key == VirtualKey.Tab)
        {
            _tabbed = true;
        }
        else if (e.Key == VirtualKey.Enter && Ui.Held() == Modifiers.None)
        {
            // Another button a person moved the keyboard to with Tab on this page, such as Back or Change…, takes Enter
            // itself; not one the keyboard fell to when Continue waited for an answer and could not have it.
            var focused = FocusManager.GetFocusedElement(Root.XamlRoot);
            // In a list that is open, Enter takes the item it is on.
            if ((_tabbed && focused is Button && !ReferenceEquals(focused, _next)) || focused is ComboBoxItem)
            {
                return;
            }
            if (_next.IsEnabled)
            {
                Next();
            }
            e.Handled = true;
        }
    }
}
