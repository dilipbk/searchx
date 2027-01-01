using System.Reflection;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// The settings window, first-run setup and "Check for updates" (#57), and
/// applying the settings the interface applies itself: the hotkeys, the theme and
/// start at login. The core keeps every setting and decides what can be used
/// (ADR 0004, ADR 0005); the app registers, draws and writes the Run value.
/// </summary>
public partial class App
{
    private SettingsModel? _settingsModel;
    private AppSettings? _applied;
    private SettingsWindow? _settingsWindow;
    private SetupModel? _setupModel;
    private SetupWindow? _setupWindow;
    private UpdateCheckWindow? _updateWindow;
    private int _updateCheck;

    /// <summary>The settings window's model; null without a data folder.</summary>
    internal SettingsModel? Settings => _settingsModel;

    internal SettingsWindow? SettingsWindowShown => _settingsWindow;
    internal SetupModel? Setup => _setupModel;
    internal SetupWindow? SetupWindowShown => _setupWindow;
    internal UpdateCheckWindow? UpdateWindowShown => _updateWindow;

    /// <summary>The hidden window the hotkey is registered for; for the self-check, which holds keys from another.</summary>
    internal nint MessageHandle => _messages!.Handle;

    /// <summary>What the last "Check for updates" came to; null until one has.</summary>
    internal ReleaseOutcome? LastUpdateOutcome { get; private set; }

    /// <summary>
    /// The Run key start at login is written under: the per-user one, or for the
    /// self-check a key of its own, removed when it ends, so that a check run on a
    /// person's PC never touches whether their Ferrolight starts at login.
    /// </summary>
    internal string RunKey { get; private set; } = RunAtLogin.RunKey;

    /// <summary>This app's version, as "Check for updates" compares it with the newest release: 0.0.0 in local and CI builds.</summary>
    internal static string AppVersion { get; } =
        (typeof(App).Assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion ?? "0.0.0").Split('+')[0];

    /// <summary>The program's path, which start at login writes in the Run key.</summary>
    internal static string ExePath => Environment.ProcessPath ?? Path.Combine(AppContext.BaseDirectory, "Ferrolight.exe");

    /// <summary>The user folder, which settings.toml writes as ~.</summary>
    private string Home => IndexedFolder ?? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);

    /// <summary>
    /// Reads the settings into the settings window's model, registers the hotkey
    /// they name, applies the theme and start at login, and shows first-run setup
    /// while it is due.
    /// </summary>
    private void StartSettings()
    {
        if (_options.SelfCheckReport is not null)
        {
            RunKey = $@"{SelfCheck.SelfCheckRunKeys}\Run {Environment.ProcessId}";
        }
        _settingsModel = SettingsModel.Over(_core!, Home);
        if (_settingsModel is not null)
        {
            _settingsModel.OnChange = ApplySettings;
            // While keys are recorded, the hotkeys in use are let go, so they reach the window recording them.
            _settingsModel.OnRecordingHotKey = recording =>
            {
                if (recording)
                {
                    UnregisterHotKeys();
                }
                else
                {
                    RegisterHotKey();
                    RegisterClipboardHotKey();
                    RegisterWindowsHotKey();
                    RegisterItemHotKeys();
                }
            };
            _settingsModel.TypedBy = keys => TypedText.By(keys);
        }
        ApplyAppSettings();
        if (_core!.SetupDue)
        {
            ShowSetup();
        }
    }

    /// <summary>Registers the hotkey the settings name, and tells the settings window and setup what came of it.</summary>
    internal void RegisterHotKey()
    {
        var handle = _messages!.Handle;
        HotKey.Unregister(handle);
        var keys = _settingsModel?.Settings.Hotkey ?? _core!.SettingText(SettingKeys.Hotkey) ?? HotKeyStatus.DefaultKeys;
        HotKeyStatus = HotKey.Register(handle, keys);
        if (HotKeyStatus.State != HotKeyState.Registered)
        {
            Log.Error($"the hotkey could not be registered: {HotKeyStatus.MenuText}.");
        }
        if (_setupModel is not null && _setupWindow is not null)
        {
            // Setup also tells the settings model, and chooses other keys if these are taken.
            _setupModel.HotKeyApplied(HotKeyStatus);
        }
        else
        {
            _settingsModel?.HotKeyApplied(HotKeyStatus);
        }
    }

    /// <summary>What registering the clipboard history's hotkey came to; null while there is none.</summary>
    internal HotKeyStatus? ClipboardHotKeyStatus { get; private set; }

    /// <summary>Registers the clipboard history's hotkey, if the settings name one, and tells the settings model, which setup shows too, what came of it.</summary>
    private void RegisterClipboardHotKey()
    {
        ClipboardHotKeyStatus = RegisterListHotKey(HotKey.ClipboardId, _settingsModel?.Settings.ClipboardHotkey, "the clipboard history's");
        _settingsModel?.ClipboardHotKeyApplied(ClipboardHotKeyStatus);
    }

    /// <summary>What registering the open windows' hotkey came to; null while there is none.</summary>
    internal HotKeyStatus? WindowsHotKeyStatus { get; private set; }

    /// <summary>Registers the open windows' hotkey, if the settings name one, and tells the settings model what came of it.</summary>
    private void RegisterWindowsHotKey()
    {
        WindowsHotKeyStatus = RegisterListHotKey(HotKey.WindowsId, _settingsModel?.Settings.WindowsHotkey, "the open windows'");
        _settingsModel?.WindowsHotKeyApplied(WindowsHotKeyStatus);
    }

    /// <summary>Registers <paramref name="keys"/>, if there are any, as the hotkey <paramref name="id"/>, <paramref name="whose"/> as the log names it, in place of those before.</summary>
    private HotKeyStatus? RegisterListHotKey(int id, string? keys, string whose)
    {
        HotKey.Unregister(_messages!.Handle, id);
        if (string.IsNullOrEmpty(keys))
        {
            return null;
        }
        var status = HotKey.Register(_messages.Handle, keys, id);
        if (status.State != HotKeyState.Registered)
        {
            Log.Error($"{whose} hotkey could not be registered: {status.MenuText}.");
        }
        return status;
    }

    /// <summary>The hotkeys of the Quicklinks, the Snippets and the other Items, as the settings write them, each at its id less <see cref="HotKey.FirstItemId"/>.</summary>
    private IReadOnlyList<string> _itemHotKeys = [];

    /// <summary>
    /// Registers the hotkeys the settings give Quicklinks, Snippets and other Items (ADR 0020), in
    /// place of those registered before. One that another app holds stays in the settings,
    /// whose window says so, and is tried again here, as at the next start.
    /// </summary>
    private void RegisterItemHotKeys()
    {
        UnregisterItemHotKeys();
        _itemHotKeys = _settingsModel?.Settings.ItemHotkeys ?? [];
        var statuses = _itemHotKeys.Select((keys, at) => HotKey.Register(_messages!.Handle, keys, HotKey.FirstItemId + at)).ToDictionary(status => status.Keys);
        foreach (var status in statuses.Values.Where(status => status.State != HotKeyState.Registered))
        {
            Log.Error($"the hotkey of a Quicklink, a Snippet or another Item could not be registered: {status.MenuText}.");
        }
        _settingsModel?.ItemHotKeysApplied(statuses);
    }

    private void UnregisterItemHotKeys()
    {
        for (var at = 0; at < _itemHotKeys.Count; at++)
        {
            HotKey.Unregister(_messages!.Handle, HotKey.FirstItemId + at);
        }
    }

    /// <summary>Lets every hotkey go.</summary>
    private void UnregisterHotKeys()
    {
        HotKey.Unregister(_messages!.Handle);
        HotKey.Unregister(_messages.Handle, HotKey.ClipboardId);
        HotKey.Unregister(_messages.Handle, HotKey.WindowsId);
        UnregisterItemHotKeys();
    }

    /// <summary>
    /// What the hotkey of the app <paramref name="aumid"/> does with its windows: minimises
    /// the one in front, or else brings the one used last to the front, also when it is
    /// minimised.
    /// </summary>
    private AppSwitch SwitchTo(string aumid)
    {
        bool IsOf(nint window) => AppWindowRules.IsOf(aumid, AppWindows.OwnerOf(window), AppList.Entries);
        var front = AppWindows.Front;
        if (front != 0 && IsOf(front))
        {
            return AppWindows.Minimise(front) ? AppSwitch.Minimised : AppSwitch.NoWindow;
        }
        return AppWindowRules.UsedLast(AppWindows.All().Where(IsOf).ToArray(), AppWindows.IsMinimised) is var window and not 0 && AppWindows.BringToFront(window)
            ? AppSwitch.BroughtToFront
            : AppSwitch.NoWindow;
    }

    /// <summary>
    /// Applies what changed among the settings the interface applies itself, as the
    /// Mac's applySettings: the hotkeys are registered again, the theme drawn, and the
    /// Run value written or taken away; at launch, all of them, so a Run value
    /// naming a folder Ferrolight was moved from is written again.
    /// </summary>
    private void ApplyAppSettings()
    {
        if ((_settingsModel?.Settings ?? AppSettings.Read(_core!)) is not AppSettings now)
        {
            // No data folder: the hotkey before one is chosen.
            RegisterHotKey();
            return;
        }
        var changes = AppSettings.Changes(_applied, now);
        _applied = now;
        if (_settingsModel?.IsRecordingHotKey != true)
        {
            var clipboard = changes.HasFlag(AppliedSettings.ClipboardHotkey);
            var windows = changes.HasFlag(AppliedSettings.WindowsHotkey);
            var items = changes.HasFlag(AppliedSettings.ItemHotkeys);
            if (items)
            {
                // Their keys may be those of a hotkey that is registered before them now.
                UnregisterItemHotKeys();
            }
            if (clipboard)
            {
                // Its keys may be the hotkey's now, which is registered first.
                HotKey.Unregister(_messages!.Handle, HotKey.ClipboardId);
            }
            if (windows)
            {
                HotKey.Unregister(_messages!.Handle, HotKey.WindowsId);
            }
            if (changes.HasFlag(AppliedSettings.Hotkey))
            {
                RegisterHotKey();
            }
            if (clipboard)
            {
                RegisterClipboardHotKey();
            }
            if (windows)
            {
                RegisterWindowsHotKey();
            }
            if (items)
            {
                RegisterItemHotKeys();
            }
        }
        if (changes.HasFlag(AppliedSettings.Theme) && _options.Theme is null)
        {
            _panel?.ApplyTheme(Ui.Theme(now.Theme));
        }
        if (changes.HasFlag(AppliedSettings.StartAtLogin) && !RunAtLogin.Apply(now.StartAtLogin, ExePath, RunKey))
        {
            Log.Error($"start at login could not be {(now.StartAtLogin ? "turned on" : "turned off")}: Windows did not let the Run key be changed.");
        }
    }

    /// <summary>"Settings…": shows the settings window, in front, making it if it is not open.</summary>
    internal void ShowSettings()
    {
        if (_settingsModel is null)
        {
            ErrorBox.Show($"Ferrolight's settings cannot be shown: its data folder ({DataFolder ?? "none"}) could not be used.");
            return;
        }
        if (_settingsWindow is null)
        {
            _settingsModel.Refresh();
            _settingsWindow = new SettingsWindow(_settingsModel, PickFolder, OpenSettingsFile);
            _settingsWindow.Closed += (_, _) => _settingsWindow = null;
        }
        _settingsWindow.Activate();
        WindowStyle.BringToFront(Ui.Handle(_settingsWindow));
    }

    /// <summary>First-run setup, or "Continue setup…": shows it where it was left, in front, with what came of registering the hotkey.</summary>
    internal void ShowSetup()
    {
        if (_settingsModel is null)
        {
            return;
        }
        var handle = _messages!.Handle;
        _setupModel ??= new SetupModel(_settingsModel, Home, new SetupSenses
        {
            IsFree = keys => HotKey.IsFree(handle, keys),
            Finish = _core!.FinishSetup,
        });
        if (_setupWindow is null)
        {
            _setupWindow = new SetupWindow(_setupModel, PickFolder);
            _setupWindow.Finished += () => _setupWindow?.Close();
            _setupWindow.Closed += (_, _) => _setupWindow = null;
        }
        _setupWindow.Activate();
        WindowStyle.BringToFront(Ui.Handle(_setupWindow));
        // Another app holding the keys is said, and others chosen, as setup opens.
        _setupModel.HotKeyApplied(HotKeyStatus);
    }

    /// <summary>Windows' folder picker over <paramref name="owner"/>, starting in the user folder.</summary>
    private string? PickFolder(nint owner, string title) => FolderPicker.Pick(owner, title, Home);

    /// <summary>"Open settings.toml": in the app Windows opens it with, or Notepad.</summary>
    private void OpenSettingsFile()
    {
        if (_core!.SettingsPath is string path && OpenFailure.Line(path, "opened", Opener.OpenTextFile(path)) is string line)
        {
            Log.Error(line);
        }
    }

    /// <summary>
    /// "Check for updates…" (ADR 0006): asks GitHub once, through the one address
    /// the core gives, and shows what the core makes of the answer. Nothing about
    /// the person is sent, and nothing is downloaded. Closing the window, or asking
    /// again, drops an answer still on its way.
    /// </summary>
    internal async void CheckForUpdates()
    {
        if (_updateWindow is null)
        {
            _updateWindow = new UpdateCheckWindow();
            _updateWindow.Closed += (_, _) =>
            {
                _updateWindow = null;
                _updateCheck++;
            };
            _updateWindow.TryAgain += CheckForUpdates;
            _updateWindow.OpenPage += page =>
            {
                if (Opener.Open(page) is var error and not 0)
                {
                    Log.Error($"the release page {page} could not be opened (error {error}).");
                }
            };
        }
        var theme = _settingsModel?.Settings.Theme ?? "system";
        var check = ++_updateCheck;
        _updateWindow.Show(UpdateCheckText.Checking, theme);
        _updateWindow.Activate();
        WindowStyle.BringToFront(Ui.Handle(_updateWindow));
        var (status, body) = await PlainRequest.GetAnyAsync(CoreLibrary.LatestReleaseUrl, "application/vnd.github+json");
        if (check != _updateCheck || _updateWindow is null)
        {
            return;
        }
        var outcome = CoreLibrary.ReadLatestRelease(status, body, AppVersion);
        LastUpdateOutcome = outcome;
        _updateWindow.Show(UpdateCheckText.For(outcome, AppVersion), theme);
    }

    /// <summary>Closes the settings, setup and update windows, as Ferrolight quits.</summary>
    private void CloseSettingsWindows()
    {
        _settingsWindow?.Close();
        _setupWindow?.Close();
        _updateWindow?.Close();
    }
}
