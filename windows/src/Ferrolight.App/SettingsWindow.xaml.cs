using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;

namespace Ferrolight.App;

/// <summary>
/// The settings window: a view of settings.toml (ADR 0005), as the Mac's. Every
/// value is read from the core and changed through it, which decides what can be
/// used and says why it refused anything; the window decides nothing (ADR 0004).
/// Its controls are made once and set from the model on each change, so a hotkey
/// being recorded keeps the keyboard.
/// </summary>
public sealed partial class SettingsWindow : Window
{
    /// <summary>The search engines, by the key settings.toml writes, with their names.</summary>
    internal static readonly (string Key, string Name)[] Engines =
    [
        ("google", "Google"), ("duckduckgo", "DuckDuckGo"), ("bing", "Bing"), ("brave", "Brave Search"), ("ecosia", "Ecosia"), ("kagi", "Kagi"),
    ];

    /// <summary>How long clipboard entries can be kept, in days, as on the Mac; the file's own number is listed too when it is another.</summary>
    internal static readonly uint[] KeepDays = [1, 7, 30, 90, 365];

    private static readonly string[] Themes = ["system", "light", "dark"];

    private readonly SettingsModel _model;
    private readonly Func<nint, string, string?> _pickFolder;
    private readonly Action _openFile;
    private bool _setting;

    private readonly InfoBar _banner = new() { IsClosable = false, Margin = new Thickness(0, 0, 0, 12) };
    private readonly ScrollViewer _scroll = new() { Padding = new Thickness(24, 20, 24, 20) };
    /// <summary>The banner's own "Open settings.toml", so what fixes the file is beside what says it is wrong.</summary>
    private readonly Button _openFromBanner = new() { Content = "Open settings.toml" };
    private readonly HotKeyRecorder _hotkey;
    private readonly HotKeyRecorder _clipboardHotkey;
    private readonly HotKeyRecorder _windowsHotkey;
    private readonly CheckBox _showWindows = new() { Content = "Show open windows in search" };
    private readonly ComboBox _theme = new() { MinWidth = 180 };
    private readonly CheckBox _startAtLogin = new() { Content = "Start Ferrolight when you sign in" };
    private readonly StackPanel _indexed = new() { Spacing = 4 };
    private readonly CheckBox _drives = new() { Content = "Also search this PC's built-in drives" };
    private readonly StackPanel _excluded = new() { Spacing = 4 };
    private readonly CheckBox _keepHistory = new() { Content = "Keep a history of what you copy" };
    private readonly ComboBox _keepDays = new() { MinWidth = 180 };
    private readonly ComboBox _engine = new() { MinWidth = 180 };
    private readonly QuicklinkList _quicklinks;
    private readonly SnippetList _snippets;
    private readonly ItemList _items;
    private readonly CheckBox _rates = new() { Content = "Download exchange rates once a day" };
    private readonly TextBlock _path = Ui.Words("", secondary: true, size: 12);
    private readonly StackPanel _notices = new() { Spacing = 2 };
    private readonly List<Control> _changing = [];

    /// <summary>
    /// The window over <paramref name="model"/>; <paramref name="pickFolder"/> shows
    /// Windows' folder picker over the window with the title given, and
    /// <paramref name="openFile"/> opens settings.toml in a text editor.
    /// </summary>
    public SettingsWindow(SettingsModel model, Func<nint, string, string?> pickFolder, Action openFile)
    {
        InitializeComponent();
        _model = model;
        _pickFolder = pickFolder;
        _openFile = openFile;
        _hotkey = new HotKeyRecorder(model, SettingKeys.Hotkey, "Hotkey");
        _clipboardHotkey = new HotKeyRecorder(model, SettingKeys.ClipboardHotkey, "Clipboard hotkey");
        _windowsHotkey = new HotKeyRecorder(model, SettingKeys.WindowsHotkey, "Open windows hotkey");
        _quicklinks = new QuicklinkList(model);
        _snippets = new SnippetList(model);
        _items = new ItemList(model);
        _items.KeepFormTogether(_scroll);
        _quicklinks.KeepFormTogether(_scroll);
        _snippets.KeepFormTogether(_scroll);
        _openFromBanner.Click += (_, _) => _openFile();
        _banner.ActionButton = _openFromBanner;
        Ui.Place(this, "Ferrolight Settings", 640, 720);
        _scroll.Content = Build();
        Grid.SetRow(_scroll, 1);
        Root.Children.Add(_scroll);
        Root.PreviewKeyDown += OnPreviewKeyDown;
        _model.Changed += Render;
        Closed += (_, _) =>
        {
            _model.Changed -= Render;
            _model.CancelRecordingHotKey();
            _model.CancelQuicklink();
            _model.CancelSnippet();
            _model.ForgetRemovedSnippet();
            _model.CancelItem();
        };
        Render();
    }

    /// <summary>The root of the window's contents, which the snapshot mode renders.</summary>
    public FrameworkElement Contents => Root;

    /// <summary>What the hotkey's button says now; for the checks.</summary>
    internal string HotKeyButtonText => _hotkey.Button.Content as string ?? "";

    /// <summary>What the clipboard hotkey's button says now; for the checks.</summary>
    internal string ClipboardHotKeyButtonText => _clipboardHotkey.Button.Content as string ?? "";

    /// <summary>Scrolls the clipboard hotkey into view, for its pictures.</summary>
    internal void ShowClipboardHotKey() => _clipboardHotkey.View.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });

    /// <summary>What the open windows' row and hotkey say now; for the checks.</summary>
    internal (bool ShowsInSearch, string HotKey) WindowsShown => (_showWindows.IsChecked == true, _windowsHotkey.Button.Content as string ?? "");

    /// <summary>Scrolls the open windows' settings into view, for their pictures.</summary>
    internal void ShowWindowsSettings() => _windowsHotkey.View.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });

    /// <summary>Scrolls the start of the Quicklinks to the window's top, for their pictures.</summary>
    internal void ShowQuicklinks() => _quicklinks.View.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false, VerticalAlignmentRatio = 0 });

    /// <summary>What the fields of the Quicklink being added or changed hold; null while there is none. For the checks.</summary>
    internal Quicklink? QuicklinkTyped => _quicklinks.Typed;

    /// <summary>Scrolls the start of the Snippets to the window's top, for their pictures.</summary>
    internal void ShowSnippets() => _snippets.View.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false, VerticalAlignmentRatio = 0 });

    /// <summary>What the fields of the Snippet being added or changed hold; null while there is none. For the checks.</summary>
    internal Snippet? SnippetTyped => _snippets.Typed;

    /// <summary>Whether all of the Snippet's form is in sight; for the checks.</summary>
    internal bool SnippetFormInSight => _snippets.IsFormInSight(_scroll);

    /// <summary>The rows of the Snippets; for the checks.</summary>
    internal IReadOnlyList<ListRow> SnippetRowsShown => _snippets.RowsShown;

    /// <summary>Scrolls the start of the Items with a Keyword or a hotkey to the window's top, for their pictures.</summary>
    internal void ShowItems() => _items.View.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false, VerticalAlignmentRatio = 0 });

    /// <summary>What the form of the Item being changed holds; null while there is none. For the checks.</summary>
    internal ItemKeys? ItemTyped => _items.Typed;

    /// <summary>Whether all of the Item's form is in sight; for the checks.</summary>
    internal bool ItemFormInSight => _items.IsFormInSight(_scroll);

    /// <summary>The rows of the Items with a Keyword or a hotkey, and of the Quicklinks; for the checks.</summary>
    internal (IReadOnlyList<ListRow> Items, IReadOnlyList<ListRow> Quicklinks) RowsShown => (_items.RowsShown, _quicklinks.RowsShown);

    /// <summary>What the hotkey's button on the form shown says, with what is said under it; for the checks.</summary>
    internal (string Button, string Note) FormHotKeyShown
    {
        get
        {
            var recorder = _model.ItemEdit is not null ? _items.Recorder : _model.SnippetEdit is not null ? _snippets.Recorder : _quicklinks.Recorder;
            return (recorder.Button.Content as string ?? "", string.Join("\n", recorder.Notes.Children.Select(AutomationProperties.GetName)));
        }
    }

    /// <summary>What has the keyboard in the window, as Narrator names it, "nothing" also before it is first drawn; for the checks.</summary>
    internal string KeyboardIn => Root.XamlRoot is { } drawn && FocusManager.GetFocusedElement(drawn) is FrameworkElement focused
        ? AutomationProperties.GetName(focused) is { Length: > 0 } name ? name : (focused as ContentControl)?.Content as string ?? focused.GetType().Name
        : "nothing";

    /// <summary>Gives the keyboard to the list of how long the clipboard history is kept, for the self-check.</summary>
    internal void FocusKeepDays() => _keepDays.Focus(FocusState.Keyboard);

    /// <summary>The banner's title, empty while it is closed; for the checks.</summary>
    internal string BannerTitle => _banner.IsOpen ? _banner.Title : "";

    /// <summary>The notices shown under the settings, in order; for the checks.</summary>
    internal IReadOnlyList<string> NoticesShown =>
        _hotkey.Notes.Children.Concat(_clipboardHotkey.Notes.Children).Concat(_windowsHotkey.Notes.Children).Concat(_notices.Children).OfType<TextBlock>().Select(text => text.Text)
            .Concat(new[] { _items.ProblemShown, _snippets.ProblemShown, _quicklinks.ProblemShown }.Where(text => text.Length > 0)).ToArray();

    private StackPanel Build()
    {
        foreach (var theme in new[] { "System", "Light", "Dark" })
        {
            _theme.Items.Add(theme);
        }
        _theme.SelectionChanged += (_, _) => Change(() => _model.SetTheme(Themes[Math.Max(0, _theme.SelectedIndex)]));
        _startAtLogin.Click += (_, _) => _model.SetStartAtLogin(_startAtLogin.IsChecked == true);
        _showWindows.Click += (_, _) => _model.SetShowWindowsInSearch(_showWindows.IsChecked == true);
        _drives.Click += (_, _) => _model.SetBuiltInDrives(_drives.IsChecked == true);
        _keepHistory.Click += (_, _) => _model.SetKeepClipboardHistory(_keepHistory.IsChecked == true);
        _keepDays.SelectionChanged += (_, _) => Change(() =>
        {
            if (_keepDays.SelectedItem is ComboBoxItem { Tag: uint days })
            {
                _model.SetClipboardKeepDays(days);
            }
        });
        foreach (var (_, name) in Engines)
        {
            _engine.Items.Add(name);
        }
        _engine.SelectionChanged += (_, _) => Change(() => _model.SetSearchEngine(Engines[Math.Max(0, _engine.SelectedIndex)].Key));
        _rates.Click += (_, _) => _model.SetDownloadExchangeRates(_rates.IsChecked == true);
        _changing.AddRange(new Control[] { _theme, _startAtLogin, _showWindows, _drives, _keepHistory, _keepDays, _engine, _rates });

        var open = new Button { Content = "Open settings.toml" };
        open.Click += (_, _) => _openFile();
        var reset = new Button { Content = "Reset to defaults…" };
        reset.Click += (_, _) =>
        {
            if (ConfirmBox.Ask(Ui.Handle(this), "Reset every setting to its default?",
                    "Your Quicklinks, Snippets, keywords and hotkeys go too. The settings file as it is now is kept beside it as settings.toml.old.", "&Reset"))
            {
                _model.Reset();
            }
        };

        return new StackPanel
        {
            Spacing = 16,
            Children =
            {
                _banner,
                Section("General",
                    Row("Hotkey", _hotkey.View),
                    Row("Appearance", _theme),
                    Row("Startup", _startAtLogin)),
                Section("Open windows",
                    Row("Search", new StackPanel
                    {
                        Spacing = 4,
                        Children = { _showWindows, Ui.Words("Found by their titles. Type /window to list them all.", secondary: true, size: 12) },
                    }),
                    Row("Open windows hotkey", new StackPanel
                    {
                        Spacing = 4,
                        Children = { _windowsHotkey.View, Ui.Words("Lists them at once, from any app.", secondary: true, size: 12) },
                    })),
                Section("Keywords and hotkeys", _items.View),
                Section("Files",
                    Row("Indexed folders", new StackPanel { Spacing = 6, Children = { _indexed, AddFolderButton(SettingKeys.IndexedFolders, "Choose a folder to index") } }),
                    Row("Built-in drives", new StackPanel
                    {
                        Spacing = 4,
                        Children = { _drives, Ui.Words("While your user folder is indexed, and without Windows' and programs' own folders. A USB or network drive is searched only if you add it above.", secondary: true, size: 12) },
                    }),
                    Row("Left out", new StackPanel { Spacing = 6, Children = { _excluded, AddFolderButton(SettingKeys.ExcludedFolders, "Choose a folder to leave out") } })),
                Section("Clipboard",
                    Row("Clipboard history", _keepHistory),
                    Row("Keep entries for", _keepDays),
                    Row("Clipboard hotkey", new StackPanel
                    {
                        Spacing = 4,
                        Children = { _clipboardHotkey.View, Ui.Words("Shows the clipboard history at once, from any app.", secondary: true, size: 12) },
                    })),
                Section("Snippets",
                    Ui.Words("Text you paste by its name, its keyword or its hotkey.", secondary: true, size: 12),
                    _snippets.View),
                Section("Web search",
                    Row("Search engine", _engine)),
                Section("Quicklinks", _quicklinks.View),
                Section("Privacy",
                    Row("Exchange rates", _rates)),
                _notices,
                new StackPanel
                {
                    Spacing = 6,
                    Children =
                    {
                        Ui.Words("Every setting is kept in settings.toml, which you can also edit in a text editor; Ferrolight follows it as soon as it is saved.", secondary: true, size: 12),
                        _path,
                        new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8, Children = { open, reset } },
                    },
                },
            },
        };
    }

    private Button AddFolderButton(string key, string title)
    {
        var add = new Button { Content = "Add folder…" };
        add.Click += (_, _) =>
        {
            if (_pickFolder(Ui.Handle(this), title) is string path)
            {
                _model.AddFolder(path, key);
            }
        };
        _changing.Add(add);
        return add;
    }

    private static StackPanel Section(string title, params UIElement[] rows)
    {
        var section = new StackPanel { Spacing = 10 };
        section.Children.Add(Ui.Title(title, 16));
        foreach (var row in rows)
        {
            section.Children.Add(row);
        }
        return section;
    }

    /// <summary>A setting's <paramref name="label"/>, which names its <paramref name="control"/> for Narrator too, beside it.</summary>
    internal static Grid Row(string label, FrameworkElement control)
    {
        var row = new Grid { ColumnSpacing = 16 };
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(160) });
        row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var name = Ui.Words(label);
        name.VerticalAlignment = VerticalAlignment.Top;
        name.Margin = new Thickness(0, 6, 0, 0);
        Grid.SetColumn(control, 1);
        AutomationProperties.SetName(control, label);
        row.Children.Add(name);
        row.Children.Add(control);
        return row;
    }

    /// <summary>Runs a change a person made in a list, but not one made by <see cref="Render"/> setting it.</summary>
    private void Change(Action change)
    {
        if (!_setting)
        {
            change();
        }
    }

    /// <summary>Sets every control from the model.</summary>
    private void Render()
    {
        _setting = true;
        try
        {
            var settings = _model.Settings;
            Ui.UseTheme(this, settings.Theme);

            if (settings.Damaged)
            {
                ShowBanner(InfoBarSeverity.Error, "settings.toml is not valid TOML",
                    "Nothing can be changed here until the file is fixed in a text editor, or reset.");
            }
            else if (settings.Problems.Count > 0)
            {
                ShowBanner(InfoBarSeverity.Warning,
                    settings.Problems.Count == 1 ? "One line in settings.toml could not be used" : $"{settings.Problems.Count} lines in settings.toml could not be used",
                    string.Join("\n", settings.Problems.Select(SettingsModel.Describe)) + "\nThose settings have their defaults; everything else applies.");
            }
            else
            {
                _banner.IsOpen = false;
            }

            _hotkey.Render();
            _clipboardHotkey.Render();
            _windowsHotkey.Render();
            _showWindows.IsChecked = settings.ShowWindowsInSearch;
            _items.Render();
            _snippets.Render();
            _quicklinks.Render();
            _theme.SelectedIndex = Math.Max(0, Array.IndexOf(Themes, settings.Theme));
            _startAtLogin.IsChecked = settings.StartAtLogin;
            Folders(_indexed, settings.IndexedFolders, SettingKeys.IndexedFolders, "No folder is indexed, so no file is found.");
            _drives.IsChecked = settings.BuiltInDrives;
            Folders(_excluded, settings.ExcludedFolders, SettingKeys.ExcludedFolders, "Nothing inside the indexed folders is left out.");
            _keepHistory.IsChecked = settings.KeepClipboardHistory == true;
            // Made only for a number not listed yet, never on a choice from the list: its items made again as it closes end the app.
            if (!_keepDays.Items.Cast<ComboBoxItem>().Any(item => (uint)item.Tag == settings.ClipboardKeepDays))
            {
                _keepDays.Items.Clear();
                foreach (var days in KeepDays.Contains(settings.ClipboardKeepDays) ? KeepDays : KeepDays.Append(settings.ClipboardKeepDays).Order().ToArray())
                {
                    _keepDays.Items.Add(new ComboBoxItem { Content = days == 1 ? "1 day" : $"{days} days", Tag = days });
                }
            }
            _keepDays.SelectedIndex = _keepDays.Items.Cast<ComboBoxItem>().ToList().FindIndex(item => (uint)item.Tag == settings.ClipboardKeepDays);
            _engine.SelectedIndex = Math.Max(0, Array.FindIndex(Engines, engine => engine.Key == settings.SearchEngine));
            _rates.IsChecked = settings.DownloadExchangeRates;
            _path.Text = settings.FilePath;

            _notices.Children.Clear();
            if (_model.Notice is { Key: not (SettingKeys.Hotkey or SettingKeys.ClipboardHotkey or SettingKeys.WindowsHotkey or SettingKeys.Quicklinks or SettingKeys.Snippets or SettingKeys.Items) } other)
            {
                _notices.Children.Add(Ui.Problem(SettingsModel.Sentence(other.Text)));
            }
            foreach (var control in _changing)
            {
                control.IsEnabled = !settings.Damaged;
            }
            _hotkey.IsEnabled = _clipboardHotkey.IsEnabled = _windowsHotkey.IsEnabled = !settings.Damaged;
        }
        finally
        {
            _setting = false;
        }
        if (_model.IsRecordingHotKey)
        {
            // The button keeps the keyboard, so the keys pressed reach the window.
            var recorder = _model.RecordingHotKey switch
            {
                SettingKeys.ClipboardHotkey => _clipboardHotkey,
                SettingKeys.WindowsHotkey => _windowsHotkey,
                SettingKeys.Quicklinks => _quicklinks.Recorder,
                SettingKeys.Snippets => _snippets.Recorder,
                SettingKeys.Items => _items.Recorder,
                _ => _hotkey,
            };
            recorder.Button.Focus(FocusState.Programmatic);
        }
    }

    private void ShowBanner(InfoBarSeverity severity, string title, string message)
    {
        // Opened as an error, or turned into one from a warning, as when a file with problems is then broken.
        var becomesError = severity == InfoBarSeverity.Error && (!_banner.IsOpen || _banner.Severity != severity);
        _banner.Severity = severity;
        _banner.Title = title;
        _banner.Message = message;
        _banner.IsOpen = true;
        if (becomesError)
        {
            // Every setting is turned off, so the keyboard would fall to the buttons at the bottom and scroll the
            // window past the banner: it is given the banner's own button, once the banner is drawn, keeping it in view.
            _scroll.DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, () =>
            {
                _openFromBanner.Focus(FocusState.Programmatic);
                _scroll.ChangeView(null, 0, null, disableAnimation: true);
            });
        }
    }

    private void Folders(StackPanel list, IReadOnlyList<string> folders, string key, string empty)
    {
        list.Children.Clear();
        if (folders.Count == 0)
        {
            list.Children.Add(Ui.Words(empty, secondary: true, size: 12));
            return;
        }
        for (var i = 0; i < folders.Count; i++)
        {
            var at = i;
            var remove = new Button { Content = "Remove", IsEnabled = !_model.Settings.Damaged };
            AutomationProperties.SetName(remove, $"Remove {_model.FolderShown(folders[i])}");
            remove.Click += (_, _) => _model.RemoveFolder(at, key);
            var row = new Grid { ColumnSpacing = 8 };
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            row.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var name = Ui.Words(_model.FolderShown(folders[i]));
            name.VerticalAlignment = VerticalAlignment.Center;
            Grid.SetColumn(remove, 1);
            row.Children.Add(name);
            row.Children.Add(remove);
            list.Children.Add(row);
        }
    }

    /// <summary>While the hotkey is recorded, every key pressed goes to it; Esc alone stops recording.</summary>
    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (_model.IsRecordingHotKey && !e.KeyStatus.WasKeyDown)
        {
            _model.RecordHotKey((int)e.Key, Ui.Held());
            e.Handled = true;
        }
    }
}
