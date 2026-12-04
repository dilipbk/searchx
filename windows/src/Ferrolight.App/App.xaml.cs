using Ferrolight.Core;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using CoreLibrary = Ferrolight.Core.Core;

namespace Ferrolight.App;

/// <summary>
/// Ferrolight on Windows: an icon in the notification area and a panel shown
/// by Alt+Space. It hands the core what Windows has (for now, the Settings
/// pages), shows what the core returns, and opens what is chosen (ADR 0004).
/// </summary>
public partial class App : Application
{
    private readonly Options _options = Options.Parse(Environment.GetCommandLineArgs());
    private CoreLibrary? _core;
    private SearchModel? _model;
    private PanelWindow? _panel;
    private MessageWindow? _messages;
    private TrayIcon? _tray;

    public App()
    {
        // Set before the first window, which is the only time it can be.
        if (_options.Theme is ApplicationTheme theme)
        {
            RequestedTheme = theme;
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
            _ = Snapshots.RunAsync(folder, RequestedTheme);
            return;
        }
        try
        {
            Start();
        }
        catch (InvalidOperationException exception)
        {
            // Most often the core does not match this app.
            Console.Error.WriteLine($"Ferrolight: {exception.Message}");
            Environment.Exit(1);
        }
        if (_options.SelfCheckReport is string report)
        {
            _ = SelfCheck.RunAsync(this, report);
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
            Console.Error.WriteLine($"Ferrolight: {result.Locator} could not be opened (error {error}).");
        }
    }

    private bool OnMessage(uint message, nuint wParam, nint lParam)
    {
        if (message == Messages.HotKey && wParam == HotKey.Id)
        {
            _panel?.Toggle();
            return true;
        }
        if (message == Messages.TrayIcon && _tray is not null)
        {
            switch (TrayIcon.Read(wParam, lParam, out var x, out var y))
            {
                case TrayEvent.Activate:
                    _panel?.Toggle();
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

    /// <summary>Removes the icon, gives up the hotkey and ends the app.</summary>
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
        Exit();
    }
}
