using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// Ferrolight on Windows: an icon in the notification area and a panel shown
/// by Alt+Space. It hands the core what Windows has (for now, the Settings
/// pages), shows what the core returns, and opens what is chosen (ADR 0004).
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

    public App()
    {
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
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        _model = new SearchModel(_core, Open, () => _panel?.HidePanel());
        _panel = new PanelWindow(_model);
        _model.Edit("");

        _messages = new MessageWindow(OnMessage);
        _tray = new TrayIcon(_messages.Handle);
        _tray.Add();
        HotKeyStatus = HotKey.Register(_messages.Handle);
    }

    private static void Open(Result result)
    {
        var error = Opener.Open(result.Locator);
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
                    if (_tray.ShowMenu(x, y, HotKeyStatus.MenuText) == TrayChoice.Quit)
                    {
                        Quit();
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

    /// <summary>Removes the icon, gives up the hotkey, frees the core, lets another Ferrolight start, and ends the app.</summary>
    internal void Quit()
    {
        if (_messages is not null)
        {
            HotKey.Unregister(_messages.Handle);
        }
        _tray?.Dispose();
        _messages?.Dispose();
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
