using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Windows.ApplicationModel;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// Ferrolight on Windows: an icon in the notification area and a panel shown
/// by Alt+Space. It hands the core what Windows has (the apps Start shows and
/// the Settings pages), shows what the core returns, and opens what is chosen
/// (ADR 0004).
/// </summary>
public partial class App : Application
{
    private readonly LaunchOptions _options = LaunchOptions.Parse(Environment.GetCommandLineArgs());
    private SingleInstance? _instance;
    private CoreLibrary? _core;
    private SearchModel? _model;
    private PanelWindow? _panel;
    private MessageWindow? _messages;
    private TrayIcon? _tray;
    private AppWatcher? _apps;
    private AppIcons? _icons;
    private PackageCatalog? _packages;
    private DispatcherQueue? _dispatcher;

    public App()
    {
        // The self-check learns and forgets as a person would, so it never uses the folder a person's Ferrolight keeps that in.
        DataFolder = _options.SelfCheckReport is null
            ? UserDataFolder()
            : Path.Combine(Path.GetTempPath(), $"ferrolight-self-check-{Guid.NewGuid():N}");
        // Set before the first window, which is the only time it can be.
        if (_options.Theme is PanelTheme theme)
        {
            RequestedTheme = theme == PanelTheme.Dark ? ApplicationTheme.Dark : ApplicationTheme.Light;
        }
        InitializeComponent();
    }

    internal CoreLibrary Core => _core!;
    internal SearchModel Model => _model!;
    internal PanelWindow Panel => _panel!;
    internal TrayIcon Tray => _tray!;
    internal HotKeyStatus HotKeyStatus { get; private set; }
    internal AppWatcher Apps => _apps!;
    internal AppIcons Icons => _icons!;

    /// <summary>
    /// The folder Ferrolight saves in, what it learns from what is chosen among the
    /// rest: <c>%LOCALAPPDATA%\Ferrolight</c>, or null if Windows has no such
    /// folder. For the self-check, a folder of its own under the temporary folder.
    /// </summary>
    internal string? DataFolder { get; }

    /// <summary>The question "Forget what Ferrolight learned…" asks first, in the Mac's words, and the button that forgets.</summary>
    internal const string ForgetQuestion = "Forget what Ferrolight has learned?";
    internal const string ForgetExplanation =
        "Results will be ranked as on the first day: what you chose for each search, and how often you opened things, is forgotten. It cannot be undone.";
    internal const string ForgetButton = "&Forget";

    /// <summary>Set while that question is asked: its own loop still delivers the icon's messages, so the menu can be opened again meanwhile.</summary>
    private bool _askingToForget;

    private static string? UserDataFolder() =>
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData) is { Length: > 0 } local ? Path.Combine(local, "Ferrolight") : null;

    /// <summary>Whether Windows reports Store apps being installed and removed; if not, their folder is watched instead.</summary>
    internal bool WatchesPackages => _packages is not null;

    /// <summary>The last reading of Start's app list, every entry, and the apps among them handed to the core.</summary>
    internal (IReadOnlyList<ShellApp> Entries, IReadOnlyList<Item> Apps) AppList { get; private set; } = ([], []);

    /// <summary>The app list was read and the panel's Results refreshed. Raised on the UI thread.</summary>
    internal event Action? AppsListed;

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        if (_options.SnapshotsFolder is string folder)
        {
            // Its own core and window, beside any Ferrolight already running.
            _ = Snapshots.RunAsync(folder, RequestedTheme == ApplicationTheme.Dark ? PanelTheme.Dark : PanelTheme.Light);
            return;
        }

        _instance = SingleInstance.Claim();
        if (_instance is null)
        {
            if (_options.SelfCheckReport is string busy)
            {
                var report = new CheckReport(busy);
                report.Fail("another Ferrolight is already running, so this one could not check itself");
                report.WriteAndExit();
            }
            // Started again while running: the running one shows its panel, and this one ends.
            if (!SingleInstance.ShowRunningPanel())
            {
                Log.Error("another Ferrolight holds this session, but its window was not found to show its panel.");
            }
            Exit();
            return;
        }

        try
        {
            Start();
        }
        catch (Exception exception)
        {
            // Most often the core is missing or does not match this app.
            Log.Error($"could not start: {exception}");
            if (_options.SelfCheckReport is string failed)
            {
                var report = new CheckReport(failed);
                report.Fail($"Ferrolight could not start: {exception}");
                report.WriteAndExit();
            }
            ErrorBox.Show($"Ferrolight could not start.\n\n{exception.Message}");
            Environment.Exit(1);
        }

        if (_options.SelfCheckReport is string path)
        {
            _ = SelfCheck.RunAsync(this, new CheckReport(path));
        }
    }

    private void Start()
    {
        _core = new CoreLibrary();
        // What is learned from what is chosen is kept there, so it survives a restart.
        if (DataFolder is null || !_core.SetDataDirectory(DataFolder))
        {
            Log.Error($"what Ferrolight learns will not be kept: the data folder ({DataFolder ?? "none"}) could not be used.");
        }
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        _model = new SearchModel(_core, Open, () => _panel?.HidePanel());
        _model.NotSaved += () => Log.Error($"what was chosen could not be saved in {DataFolder}, so it is learned only until Ferrolight quits.");
        _icons = new AppIcons();
        _panel = new PanelWindow(_model) { Icons = _icons };
        _model.Edit("");
        _dispatcher = DispatcherQueue.GetForCurrentThread();

        var folders = AppWatcher.StartMenuFolders.ToList();
        if (!WatchPackages())
        {
            folders.Add(AppWatcher.PackagesFolder);
        }
        _apps = new AppWatcher(folders, OnAppsRead,
            exception => Log.Error($"Start's app list could not be read: {exception}"));
        _apps.Start();

        _messages = new MessageWindow(OnMessage);
        _tray = new TrayIcon(_messages.Handle);
        _tray.Add();
        HotKeyStatus = HotKey.Register(_messages.Handle);
    }

    /// <summary>The apps last handed to the core; used only on the apps thread.</summary>
    private IReadOnlyList<Item>? _handed;

    /// <summary>
    /// A reading of Start's app list, on the apps thread: hands the apps to the
    /// core and refreshes the panel, unless they are the ones it already has, as
    /// when a Store app updated or a shortcut was touched without changing.
    /// </summary>
    private void OnAppsRead(List<ShellApp> entries)
    {
        var apps = AppRules.Select(entries);
        var unchanged = _handed is not null && apps.SequenceEqual(_handed);
        if (!unchanged)
        {
            // Icons are kept by locator: an app read again keeps the icon already fetched.
            _core!.ReplaceItems(Kind.App, apps);
            _handed = apps;
        }
        _dispatcher!.TryEnqueue(() =>
        {
            AppList = (entries, apps);
            if (!unchanged)
            {
                _model!.Refresh();
            }
            AppsListed?.Invoke();
        });
    }

    /// <summary>
    /// Asks Windows to report Store apps installed, updated and removed for this
    /// person, which it does for an app without package identity. False if it
    /// cannot, and their folder is watched instead.
    /// </summary>
    private bool WatchPackages()
    {
        try
        {
            var catalog = PackageCatalog.OpenForCurrentUser();
            catalog.PackageInstalling += (_, args) => { if (args.IsComplete) _apps?.Signal(); };
            catalog.PackageUninstalling += (_, args) => { if (args.IsComplete) _apps?.Signal(); };
            catalog.PackageUpdating += (_, args) => { if (args.IsComplete) _apps?.Signal(); };
            catalog.PackageStatusChanged += (_, _) => _apps?.Signal();
            _packages = catalog;
            return true;
        }
        catch (Exception exception)
        {
            Log.Error($"Windows does not report Store apps installed or removed ({exception.Message}); watching their folder instead.");
            return false;
        }
    }

    private static void Open(Result result)
    {
        var error = result.Kind == Kind.App ? Opener.OpenApp(result.Locator) : Opener.Open(result.Locator);
        if (error != 0)
        {
            Log.Error($"{result.Locator} could not be opened (error {error}).");
        }
    }

    private bool OnMessage(uint message, nuint wParam, nint lParam)
    {
        if (message == Messages.HotKey && wParam == HotKey.Id)
        {
            _panel?.Toggle();
            return true;
        }
        if (message == Messages.ShowPanel)
        {
            _panel?.ShowPanel();
            return true;
        }
        if (message == Messages.TrayIcon && _tray is not null)
        {
            switch (TrayIcon.Read(wParam, lParam, out var x, out var y))
            {
                case TrayEvent.Activate:
                    _panel?.ToggleFromIcon();
                    break;
                case TrayEvent.Menu:
                    switch (_tray.ShowMenu(x, y, HotKeyStatus.MenuText))
                    {
                        case TrayChoice.ForgetLearned:
                            ForgetLearned();
                            break;
                        case TrayChoice.Quit:
                            Quit();
                            break;
                    }
                    break;
            }
            return true;
        }
        if (message == Messages.TaskbarCreated)
        {
            _tray?.Add();
        }
        return false;
    }

    /// <summary>
    /// "Forget what Ferrolight learned…": asks first, as on the Mac, then forgets
    /// everything learned from what was chosen, so Results rank as on the first
    /// day. Chosen again while it is asking, it does nothing.
    /// </summary>
    internal void ForgetLearned()
    {
        if (_askingToForget)
        {
            return;
        }
        _askingToForget = true;
        try
        {
            // In front, as the menu just put it, so the question opens in front with the keyboard in it.
            var owner = _messages!.Handle;
            WindowStyle.BringToFront(owner);
            if (ConfirmBox.Ask(owner, ForgetQuestion, ForgetExplanation, ForgetButton) && !_model!.ForgetEverythingLearned())
            {
                Log.Error("Ferrolight could not save that it forgot what it learned.");
            }
        }
        finally
        {
            _askingToForget = false;
        }
    }

    /// <summary>Removes the icon, gives up the hotkey, frees the core, lets another Ferrolight start, and ends the app.</summary>
    internal void Quit()
    {
        if (_messages is not null)
        {
            HotKey.Unregister(_messages.Handle);
        }
        _tray?.Dispose();
        _messages?.Dispose();
        _apps?.Dispose();
        _icons?.Dispose();
        if (_panel is not null)
        {
            _panel.AllowsClosing = true;
            _panel.Close();
        }
        // The core is not freed when the process ends, so it is freed here, as the boundary asks.
        _core?.Dispose();
        _instance?.Dispose();
        Exit();
    }
}
