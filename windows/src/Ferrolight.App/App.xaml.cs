using System.Globalization;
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
/// the Settings pages, the region Windows is set to, now and whenever it
/// changes) and the user folder to index, has the core read its settings file
/// again whenever it changes on disk, shows what the core returns, opens what
/// is chosen and copies the answer chosen, records what is copied while the
/// person keeps a clipboard history and pastes an entry chosen, and downloads
/// the exchange rates when the core says they are due (ADR 0004, ADR 0006).
/// </summary>
public partial class App : Application
{
    private readonly LaunchOptions _options = LaunchOptions.Parse(Environment.GetCommandLineArgs());
    private SingleInstance? _instance;
    private CoreLibrary? _core;
    private SearchModel? _model;
    private PanelWindow? _panel;
    private CopiedLine? _copiedLine;
    private MessageWindow? _messages;
    private TrayIcon? _tray;
    private AppWatcher? _apps;
    private Icons? _icons;
    private DispatcherQueueTimer? _followIndex;
    private IndexStatus _followedStatus;
    private PackageCatalog? _packages;
    private DispatcherQueue? _dispatcher;
    private ExchangeRateRefresher? _rates;
    private Timer? _ratesTimer;
    private SettingsFileWatcher? _settingsFile;
    private volatile string? _exchangeRatesProblem;

    /// <summary>
    /// Why the last download of the exchange rates failed; null if none has, or
    /// one has succeeded since. Written on the thread that downloaded them, so
    /// read from any thread.
    /// </summary>
    internal string? ExchangeRatesProblem => _exchangeRatesProblem;

    public App()
    {
        // The self-check learns and forgets as a person would, so it never uses the folder a person's Ferrolight keeps that in;
        // nor does --measure, which keeps everything in its workspace.
        DataFolder = _options.Measure is { } measure ? measure.Data
            : _options.SelfCheckReport is null ? KnownFolders.DataFolder
            : Path.Combine(Path.GetTempPath(), $"ferrolight-self-check-{Guid.NewGuid():N}");
        // Set before the first window, which is the only time it can be.
        // A contrast theme is Windows' own, turned on by CI: under it the app's light or dark theme is not used.
        if (_options.Theme is PanelTheme theme)
        {
            RequestedTheme = theme == PanelTheme.Dark ? ApplicationTheme.Dark : ApplicationTheme.Light;
        }
        InitializeComponent();
    }

    internal CoreLibrary Core => _core!;
    internal SearchModel Model => _model!;
    internal PanelWindow Panel => _panel!;
    /// <summary>The line that says something was copied; null until something is.</summary>
    internal CopiedLine? CopiedLine => _copiedLine;
    internal TrayIcon Tray => _tray!;
    internal HotKeyStatus HotKeyStatus { get; private set; }
    internal AppWatcher Apps => _apps!;
    internal Icons Icons => _icons!;

    /// <summary>The folder indexed: the user folder; null if Windows did not say where it is.</summary>
    internal string? IndexedFolder { get; } = KnownFolders.Profile;

    /// <summary>What starting to index the user folder came to; null while it is starting.</summary>
    internal IndexFolderOutcome? Indexing { get; private set; }

    /// <summary>Indexing the user folder has started, or could not. Raised on the UI thread.</summary>
    internal event Action? IndexingStarted;

    /// <summary>The menu's line about the file index, as it is now.</summary>
    internal string IndexLine => IndexStatusText.MenuText(Indexing, _core!.IndexStatus(), CultureInfo.CurrentCulture);

    /// <summary>
    /// The folder Ferrolight saves in, the file index and what it learns from what
    /// is chosen among the rest: <c>%LOCALAPPDATA%\Ferrolight</c>, or null if
    /// Windows has no such folder. For the self-check, a folder of its own under the
    /// temporary folder.
    /// </summary>
    internal string? DataFolder { get; }

    /// <summary>The question "Forget what Ferrolight learned…" asks first, in the Mac's words, and the button that forgets.</summary>
    internal const string ForgetQuestion = "Forget what Ferrolight has learned?";
    internal const string ForgetExplanation =
        "Results will be ranked as on the first day: what you chose for each search, and how often you opened things, is forgotten. It cannot be undone.";
    internal const string ForgetButton = "&Forget";

    /// <summary>Set while that question is asked: its own loop still delivers the icon's messages, so the menu can be opened again meanwhile.</summary>
    private bool _askingToForget;

    /// <summary>Whether Windows reports Store apps being installed and removed; if not, their folder is watched instead.</summary>
    internal bool WatchesPackages => _packages is not null;

    /// <summary>How many times Windows has reported a Store package changing, a step of its progress included, for the self-check's idle reading (#219).</summary>
    internal int PackageEvents => Volatile.Read(ref _packageEvents);

    /// <summary>The last such report: what happened to which package.</summary>
    internal string? LastPackageEvent { get; private set; }

    /// <summary>The threads Windows reported them on, which the app did not start and cannot name.</summary>
    internal ICollection<uint> PackageEventThreads => _packageEventThreads.Keys;

    private int _packageEvents;
    private readonly System.Collections.Concurrent.ConcurrentDictionary<uint, byte> _packageEventThreads = new();

    /// <summary>The last reading of Start's app list, every entry, and the apps among them handed to the core.</summary>
    internal (IReadOnlyList<ShellApp> Entries, IReadOnlyList<Item> Apps) AppList { get; private set; } = ([], []);

    /// <summary>The app list was read and the panel's Results refreshed. Raised on the UI thread.</summary>
    internal event Action? AppsListed;

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        // Before any window is made; the app's resources cannot be reached before it is launched (0x8000FFFF).
        try
        {
            TokenResources.AddTo(Resources);
        }
        catch (Exception exception) when (_options.SelfCheckReport is not null || _options.Measure is not null)
        {
            // There is no window yet to say why: a check or a measurement says it where CI reads it.
            var why = $"Ferrolight's resources could not be loaded: {exception}";
            if (_options.SelfCheckReport is string unloaded)
            {
                var report = new CheckReport(unloaded);
                report.Fail(why);
                report.WriteAndExit();
            }
            Measurement.Print($"measure failed: {why}");
            Environment.Exit(2);
        }
        // scripts/measure-windows.ps1: the speed, memory and idle numbers of docs/PERFORMANCE.md, over a
        // folder tree in a workspace of its own, with a core and window of its own, beside any Ferrolight
        // already running: no tray icon, hotkey, Run key, settings file of the person's, or network request.
        if (_options.MeasureProblem is string problem)
        {
            Measurement.Print($"measure failed: {problem}");
            Environment.Exit(2);
        }
        if (_options.Measure is { } options)
        {
            if (options.WritesTreeOnly)
            {
                Environment.Exit(Measurement.WriteTree(options));
            }
            _ = Measurement.RunAsync(options);
            return;
        }
        if (_options.SnapshotsFolder is string folder)
        {
            // Its own core and window, beside any Ferrolight already running.
            _ = Snapshots.RunAsync(folder, _options.Theme ?? (RequestedTheme == ApplicationTheme.Dark ? PanelTheme.Dark : PanelTheme.Light));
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
        if (_options.SelfCheckReport is not null)
        {
            PrepareCoreForSelfCheck(_core);
        }
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        _core.ReplaceItems(Kind.Command, SystemCommands.Items);
        GiveCoreTheRegion();
        _model = new SearchModel(_core, Open, () => _panel?.HidePanel(), Copy, Paste, MakeSystemActions());
        _model.NotSaved += () => Log.Error($"what was chosen could not be saved in {DataFolder}: what was learned from it, or a calculation copied, is kept only until Ferrolight quits.");
        _icons = new Icons();
        var core = _core;
        _panel = new PanelWindow(_model)
        {
            Icons = _icons,
            FoldersWithOwnIcons = KnownFolders.WithOwnIcons(),
            UserFolder = IndexedFolder,
            ReadClipboardEntry = core.ClipboardEntry,
        };
        // What failed once the panel was hidden, as a Command, brings it back to say so on its row.
        _model.Failed += () =>
        {
            if (_panel is { IsShown: false })
            {
                _panel.ShowPanel();
            }
        };
        _model.ShownByHotKey += () => _panel?.ShowPanel(selectsQuery: false);
        _model.Copied += text =>
        {
            _panel?.Tell(CopiedLine.Words(text), "Ferrolight.Copied");
            _copiedLine ??= new CopiedLine();
            _copiedLine.Show(text, _panel!);
        };
        _panel.Shown += () => _copiedLine?.Hide();
        _panel.Shown += ReadWindowsOnceShown;
        _model.WindowClosed += title => _panel!.Tell($"Closed {title}", "Ferrolight.Window");
        _model.Edit("");
        _dispatcher = DispatcherQueue.GetForCurrentThread();
        FollowIndexWhileShown();
        StartIndexing();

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
        StartSettings();
        StartExchangeRates();
        FollowSettingsFile();
        ApplyClipboardSetting();
    }

    /// <summary>
    /// For the self-check only, before anything asks the core whether the
    /// exchange rates are due: turns their download off, in the self-check's data
    /// folder of its own, so it can see that nothing is requested then; it turns
    /// the download on later, as the menu does, to see the rates arrive.
    /// </summary>
    private static void PrepareCoreForSelfCheck(CoreLibrary core)
    {
        var outcome = core.SetSetting(SettingKeys.DownloadExchangeRates, false);
        if (outcome != SetSettingOutcome.Saved)
        {
            Log.Error($"the self-check could not turn the exchange-rate download off ({outcome}).");
        }
    }

    /// <summary>
    /// Gives the core the region Windows is set to, which decides what a
    /// currency name several countries share means ("rs" in Nepal is the
    /// Nepalese rupee), at launch and whenever the person changes it. The core
    /// refuses a region made of several countries, keeping the one it had.
    /// </summary>
    private void GiveCoreTheRegion()
    {
        var region = Region.Code();
        if (!_core!.SetRegion(region))
        {
            Log.Error($"currency names could not be read for the region \"{region}\".");
        }
    }

    /// <summary>
    /// Puts an answer chosen on the clipboard, as plain text. False if it could
    /// not, which is logged with why; the panel then stays, so the person can
    /// try again.
    /// </summary>
    private bool Copy(string text)
    {
        var outcome = _messages is null ? (CopyOutcome?)null : Clipboard.CopyText(_messages.Handle, text);
        if (outcome == CopyOutcome.Copied)
        {
            return true;
        }
        var why = outcome switch
        {
            null => "Ferrolight has no window yet to own the clipboard",
            CopyOutcome.HeldByAnotherApp => "another app holds the clipboard",
            CopyOutcome.NotEmptied => "what was on the clipboard could not be cleared",
            CopyOutcome.OutOfMemory => "Windows had no memory to give for it",
            _ => "Windows did not take it onto the clipboard",
        };
        Log.Error($"the answer could not be copied: {why}.");
        return false;
    }

    /// <summary>
    /// Asks the core now, then about once an hour, whether the exchange rates are
    /// due, and downloads them if so: the one request Ferrolight makes on its own
    /// (ADR 0006).
    /// </summary>
    private void StartExchangeRates()
    {
        var core = _core!;
        _rates = new ExchangeRateRefresher(
            core.ExchangeRatesDue,
            () => PlainRequest.GetAsync(CoreLibrary.ExchangeRatesUrl, "application/json"),
            body =>
            {
                var used = core.AcceptExchangeRates(body);
                if (used)
                {
                    _exchangeRatesProblem = null;
                }
                return used;
            },
            problem =>
            {
                _exchangeRatesProblem = problem;
                Log.Error(problem);
            });
        _rates.Check();
        _ratesTimer = new Timer(_ => _rates.Check(), null, ExchangeRateRefresher.CheckEvery, ExchangeRateRefresher.CheckEvery);
    }

    /// <summary>
    /// Has the core read its settings file again whenever it changes on disk, as
    /// after an edit in a text editor, and applies what it holds then, as the Mac
    /// does. Without a data folder there is no file to follow.
    /// </summary>
    private void FollowSettingsFile()
    {
        if (DataFolder is null || _core!.SettingsPath is not string settingsPath)
        {
            return;
        }
        try
        {
            // The watcher needs the folder, which the core makes only once it saves something.
            Directory.CreateDirectory(Path.GetDirectoryName(settingsPath)!);
            _settingsFile = new SettingsFileWatcher(
                settingsPath,
                () => _dispatcher!.TryEnqueue(ReloadSettings));
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException or ArgumentException)
        {
            Log.Error($"changes to the settings file will apply only once Ferrolight starts again: its folder ({DataFolder}) cannot be watched ({exception.Message}).");
        }
    }

    /// <summary>The settings file changed on disk: the core reads it again, and what it holds then is applied.</summary>
    private void ReloadSettings()
    {
        if (!_core!.ReloadSettings())
        {
            Log.Error("the settings could not be read again.");
        }
        ApplySettings();
    }

    /// <summary>
    /// Applies the settings as the core holds them now, after any change, as the
    /// Mac's applySettings: the core applies them itself, so the rates are
    /// downloaded at once if the download was turned on and they are due, and the
    /// Results are asked for again, to follow what changed.
    /// </summary>
    private void ApplySettings()
    {
        _rates?.Check();
        ApplyClipboardSetting();
        _settingsModel?.Refresh();
        ApplyAppSettings();
        _model?.Refresh();
    }

    /// <summary>
    /// Whether the menu's "Download exchange rates" is ticked: the setting, as
    /// the core holds it; on, its default, if it cannot be read, as on the Mac.
    /// </summary>
    internal bool DownloadExchangeRates => _core!.SettingBool(SettingKeys.DownloadExchangeRates) ?? true;

    /// <summary>
    /// Turns the daily download of exchange rates off or on, as the Mac's menu
    /// does, and applies the settings; turned on, the rates are downloaded at
    /// once if they are due. Returns the download started, if any.
    /// </summary>
    internal Task? SetDownloadExchangeRates(bool download) => SetDownloadExchangeRates(download, out _);

    private Task? SetDownloadExchangeRates(bool download, out SetSettingOutcome outcome)
    {
        outcome = _core!.SetSetting(SettingKeys.DownloadExchangeRates, download);
        if (outcome != SetSettingOutcome.Saved)
        {
            Log.Error($"the exchange-rate download could not be turned {(download ? "on" : "off")} ({outcome}).");
        }
        _model?.Refresh();
        return download ? _rates?.Check() : null;
    }

    /// <summary>
    /// "Download exchange rates" chosen in the menu: turns the download the other
    /// way and, if that could not be saved, says so in a message box, since the
    /// menu has closed and would otherwise show nothing.
    /// </summary>
    private void ChooseDownloadExchangeRates()
    {
        var download = !DownloadExchangeRates;
        SetDownloadExchangeRates(download, out var outcome);
        if (outcome == SetSettingOutcome.Saved)
        {
            return;
        }
        var why = outcome switch
        {
            SetSettingOutcome.Damaged => $"The settings file, {_core!.SettingsPath}, could not be read, so it was not changed. Correct it in a text editor, then try again.",
            SetSettingOutcome.Failed => _core!.SettingsPath is string path
                ? $"The settings file, {path}, could not be saved."
                : "Windows did not say where Ferrolight may keep its settings.",
            _ => $"The setting was refused ({outcome}).",
        };
        ErrorBox.Show($"Ferrolight could not turn the exchange-rate download {(download ? "on" : "off")}.\n\n{why}");
    }

    /// <summary>
    /// "Pause query history" chosen in the menu: pauses keeping the Queries
    /// chosen for, or takes it up again. The choice is saved with the history; if
    /// it cannot be, it holds only until Ferrolight quits, and a message box says
    /// so, since the menu has closed and would otherwise show nothing.
    /// </summary>
    private void ChoosePauseQueryHistory(bool paused)
    {
        if (_model!.SetQueryHistoryPaused(paused))
        {
            return;
        }
        Log.Error($"Ferrolight could not save that the query history is {(paused ? "paused" : "kept again")}.");
        ErrorBox.Show(
            $"Ferrolight could not save that the query history is {(paused ? "paused" : "kept again")}.\n\n"
            + $"{WhereHistoryIsKept} It is {(paused ? "paused" : "kept")} until Ferrolight quits, and then {(paused ? "kept" : "paused")} again.");
    }

    /// <summary>
    /// "Clear query history" chosen in the menu: forgets every past Query. If
    /// that cannot be saved, they are not offered until Ferrolight quits but come
    /// back after, and a message box says so, as the menu would show nothing.
    /// </summary>
    private void ClearQueryHistory()
    {
        if (_model!.ClearQueryHistory())
        {
            return;
        }
        Log.Error("Ferrolight could not clear the query history.");
        ErrorBox.Show(
            "Ferrolight could not save that the query history was cleared.\n\n"
            + $"{WhereHistoryIsKept} Past searches are not offered until Ferrolight quits, but come back after it starts again.");
    }

    /// <summary>Where the Query History is saved, for the message boxes that say it could not be.</summary>
    private string WhereHistoryIsKept => DataFolder is string folder
        ? $"The data folder, {folder}, could not be written."
        : "Windows did not say where Ferrolight may keep its data.";

    /// <summary>"Show calculation history": the panel, with <c>=</c> typed, so the calculations are listed at once.</summary>
    internal void ShowCalculationHistory()
    {
        _model!.ShowCalculationHistory();
        _panel!.ShowPanel();
    }

    /// <summary>
    /// Starts indexing the user folder and, unless the settings leave them out, the
    /// PC's built-in drives, saving the index in the data folder, on a
    /// thread of its own: loading a saved index can take a moment. The core does
    /// the rest in the background and decides what is skipped.
    /// </summary>
    private void StartIndexing()
    {
        var core = _core!;
        var thread = new Thread(() =>
        {
            IndexFolderOutcome outcome;
            Exception? failure = null;
            try
            {
                if (IndexedFolder is null || DataFolder is null)
                {
                    throw new InvalidOperationException("Windows did not say where the user folder or its data folder is.");
                }
                Directory.CreateDirectory(DataFolder);
                core.SetOwnFolders(KnownFolders.Own());
                core.SetDrives(BuiltInDrives.Folders());
                outcome = core.IndexFolders(IndexedFolder, DataFolder);
            }
            catch (Exception exception)
            {
                failure = exception;
                outcome = IndexFolderOutcome.CouldNotStart;
            }
            if (IndexStartLog.Line(IndexedFolder, outcome, failure) is string line)
            {
                Log.Error(line);
            }
            if (failure is ObjectDisposedException)
            {
                // Ferrolight is quitting: nothing went wrong, and nothing is left to show it.
                return;
            }
            _dispatcher!.TryEnqueue(() =>
            {
                Indexing = outcome;
                IndexingStarted?.Invoke();
            });
        })
        { IsBackground = true, Name = "Ferrolight index start" };
        thread.Start();
    }

    /// <summary>
    /// While the panel is shown, reads the file index's status every second and,
    /// when it changed, searches again, so files a first reading finds appear as
    /// it goes on, as on the Mac. Nothing runs while the panel is hidden.
    /// </summary>
    private void FollowIndexWhileShown()
    {
        _followIndex = _dispatcher!.CreateTimer();
        _followIndex.Interval = TimeSpan.FromSeconds(1);
        _followIndex.Tick += (_, _) =>
        {
            var status = _core!.IndexStatus();
            if (status != _followedStatus)
            {
                _followedStatus = status;
                _model!.Refresh();
            }
        };
        _panel!.Shown += () =>
        {
            _followedStatus = _core!.IndexStatus();
            _followIndex.Start();
        };
        _panel.Hidden += () => _followIndex.Stop();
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
            catalog.PackageInstalling += (_, args) => Heard($"installing {args.Package?.Id.Name} {args.Progress:0}%", args.IsComplete);
            catalog.PackageUninstalling += (_, args) => Heard($"uninstalling {args.Package?.Id.Name} {args.Progress:0}%", args.IsComplete);
            catalog.PackageUpdating += (_, args) => Heard($"updating {args.TargetPackage?.Id.Name} {args.Progress:0}%", args.IsComplete);
            catalog.PackageStatusChanged += (_, args) => Heard($"status of {args.Package?.Id.Name} changed", true);
            _packages = catalog;
            return true;
        }
        catch (Exception exception)
        {
            Log.Error($"Windows does not report Store apps installed or removed ({exception.Message}); watching their folder instead.");
            return false;
        }
    }

    /// <summary>A Store package changed, or took a step towards it: counted, and the list read again once it is done. On one of Windows' threads.</summary>
    private void Heard(string what, bool done)
    {
        Interlocked.Increment(ref _packageEvents);
        _packageEventThreads.TryAdd(Foreground.CurrentThreadId, 0);
        LastPackageEvent = what;
        if (done)
        {
            _apps?.Signal();
        }
    }

    /// <summary>
    /// What the panel has Windows do besides opening a Result (#56): run a Command,
    /// reveal in File Explorer, open with another app, run as administrator; what it
    /// has Settings do, show a Quicklink or a Snippet to change it; paste a Snippet; and
    /// what it knows of Windows to offer them: Start's entry for an app, and the
    /// command Windows registers to run a PowerShell script, read once at start.
    /// </summary>
    private SystemActions MakeSystemActions() => new()
    {
        Run = command =>
        {
            if (!CommandRunner.Run(command))
            {
                _model!.Fail(ActionFailure.Of(command));
            }
        },
        Reveal = path =>
        {
            var error = Explorer.Reveal(path);
            LogUnless(error, path, "revealed in File Explorer");
            if (error != 0)
            {
                var what = $"Couldn't show {Path.GetFileName(path)} in File Explorer";
                _model!.Fail(error == Opener.Gone ? ActionFailure.Gone(what) : new ActionFailure(what, "Windows did not open the folder. Try again"));
            }
        },
        AppsToOpen = OpenWith.Apps,
        OpenWith = (path, app) =>
        {
            if (!OpenWith.Open(path, app))
            {
                Log.Error($"{path} could not be opened with {app.Name}.");
                var what = $"Couldn't open {Path.GetFileName(path)} with {app.Name}";
                _model!.Fail(Path.Exists(path) ? new ActionFailure(what, "Windows did not open it. Try another app") : ActionFailure.Gone(what));
            }
        },
        RunAsAdministrator = launch =>
        {
            // ERROR_CANCELLED: the person said no when Windows asked; nothing to tell.
            var error = Opener.RunAsAdministrator(launch);
            if (error != 1223)
            {
                LogUnless(error, launch.File, "run as administrator");
            }
            // Any other error Windows has shown itself.
            if (error == Opener.Gone)
            {
                _model!.Fail(ActionFailure.Gone($"Couldn't run {Path.GetFileName(launch.File)}"));
            }
        },
        EditQuicklink = address =>
        {
            ShowSettings();
            _settingsModel?.EditQuicklink(address);
        },
        EditSnippet = (name, atKeyword) =>
        {
            ShowSettings();
            _settingsModel?.EditSnippet(name, atKeyword);
        },
        SaveAsSnippet = text =>
        {
            ShowSettings();
            _settingsModel?.AddSnippet(text);
        },
        PasteSnippet = text => Paste(ClipboardWriting.ForSnippet(text), dib: null, "a Snippet") == CopyOutcome.Copied,
        ClipboardText = () => Clipboard.ReadText(_messages!.Handle),
        SetKeys = item =>
        {
            ShowSettings();
            _settingsModel?.EditItem(new ItemKeys(item.Kind, item.Name, item.Locator, "", ""));
        },
        SwitchTo = SwitchTo,
        ReadWindows = ReadWindows,
        BringForward = BringForward,
        CloseWindow = CloseWindow,
        MinimizeWindow = MinimizeWindow,
        AppFor = aumid => AppList.Entries.FirstOrDefault(entry => entry.Aumid == aumid),
        PowerShellCommand = Opener.PowerShellCommand(),
    };

    /// <summary>Logs why <paramref name="path"/> could not be <paramref name="done"/>, unless <paramref name="error"/> is 0.</summary>
    private static void LogUnless(int error, string path, string done)
    {
        if (OpenFailure.Line(path, done, error) is string line)
        {
            Log.Error(line);
        }
    }

    /// <summary>
    /// For the self-check: handed what would be opened in its place, so choosing a
    /// row with Ctrl and a number, or the web search, is seen without starting a
    /// browser or Settings on the runner. Null as the app runs.
    /// </summary>
    internal static Action<Result>? OpenInstead { get; set; }

    private void Open(Result result)
    {
        if (OpenInstead is { } instead)
        {
            instead(result);
            return;
        }
        var error = result.Kind switch
        {
            Kind.App => Opener.OpenApp(result.Locator),
            Kind.File or Kind.Folder => Opener.OpenPath(result.Locator),
            Kind.Quicklink => Opener.OpenAddress(result.Locator),
            _ => Opener.Open(result.Locator),
        };
        // The words typed for a Quicklink are in its address, and are kept nowhere (ADR 0019).
        LogUnless(error, result.Kind == Kind.Quicklink ? result.Name : result.Locator, "opened");
        var what = $"Couldn't open {result.Name}";
        ActionFailure? failure = error switch
        {
            0 => null,
            Opener.Gone => ActionFailure.Gone(what),
            // Any other error Windows has shown itself, but none about a Quicklink's address.
            _ when result.Kind != Kind.Quicklink => null,
            OpenFailure.NoApp => ActionFailure.NoApp(what, result.Locator),
            _ => new ActionFailure(what, "Windows did not open it. Try again"),
        };
        if (failure is not null)
        {
            _model!.Fail(failure);
        }
    }

    /// <summary>The window in front as the hotkey of an Item was pressed, while what it does is done; null otherwise.</summary>
    private nint? _pressedOver;

    private bool OnMessage(uint message, nuint wParam, nint lParam)
    {
        if (message == Messages.HotKey && wParam == HotKey.Id)
        {
            _panel?.Toggle();
            return true;
        }
        if (message == Messages.HotKey && wParam == HotKey.ClipboardId)
        {
            // Pressed again while it shows the clipboard history, it hides the panel, as the hotkey does.
            if (_panel is { IsShown: true } && _model!.ShowsClipboardHistory)
            {
                _panel.HidePanel();
            }
            else
            {
                ShowClipboardHistory();
            }
            return true;
        }
        if (message == Messages.HotKey && wParam == HotKey.WindowsId)
        {
            if (_panel is { IsShown: true } && _model!.ShowsWindows)
            {
                _panel.HidePanel();
            }
            else
            {
                ShowWindows();
            }
            return true;
        }
        if (message == Messages.HotKey && _itemHotKeys.ElementAtOrDefault((int)wParam - HotKey.FirstItemId) is string keys)
        {
            // The core says what they do, by what is there now.
            if (_core!.Pressed(keys) is { } result)
            {
                // With the panel hidden, what it was last shown over may be another app by now.
                _pressedOver = _panel!.IsShown ? _panel.ShownOver : ForegroundApp.Window;
                _model!.Press(result);
                _pressedOver = null;
            }
            return true;
        }
        if (message == Messages.ShowPanel)
        {
            _panel?.ShowPanel();
            return true;
        }
        if (message == ClipboardContent.UpdateMessage)
        {
            ClipboardChanged();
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
                    var state = new TrayMenuState(HotKeyStatus.MenuText, () => IndexLine, DownloadExchangeRates, _model!.QueryHistoryPaused, ClipboardMenu, _core!.SetupDue, ClipboardHotKeyStatus?.ClipboardMenuText, WindowsHotKeyStatus?.WindowsMenuText);
                    var choice = _tray.ShowMenu(x, y, state);
                    if (ChooseFromClipboardMenu(choice, state.Clipboard))
                    {
                        break;
                    }
                    switch (choice)
                    {
                        case TrayChoice.ShowCalculationHistory:
                            ShowCalculationHistory();
                            break;
                        case TrayChoice.DownloadExchangeRates:
                            ChooseDownloadExchangeRates();
                            break;
                        case TrayChoice.ClearCalculationHistory:
                            if (!_model!.ClearCalculationHistory())
                            {
                                Log.Error("Ferrolight could not clear the calculation history.");
                            }
                            break;
                        case TrayChoice.PauseQueryHistory:
                            ChoosePauseQueryHistory(!state.QueryHistoryPaused);
                            break;
                        case TrayChoice.ClearQueryHistory:
                            ClearQueryHistory();
                            break;
                        case TrayChoice.ForgetLearned:
                            ForgetLearned();
                            break;
                        case TrayChoice.Settings:
                            ShowSettings();
                            break;
                        case TrayChoice.ContinueSetup:
                            ShowSetup();
                            break;
                        case TrayChoice.CheckForUpdates:
                            CheckForUpdates();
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
        // Windows' mode or a contrast theme changing recolours the taskbar, and the tray glyph with it (#156).
        if (message == Messages.SettingChange)
        {
            _tray?.FollowTaskbar();
        }
        if (Region.ChangedBy(message, lParam))
        {
            // Language & region changed: the region may have, and with it what a currency name means.
            GiveCoreTheRegion();
            _model?.Refresh();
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

    /// <summary>Removes the icon, gives up the hotkeys, frees the core, lets another Ferrolight start, and ends the app.</summary>
    internal void Quit()
    {
        if (_messages is not null)
        {
            UnregisterHotKeys();
        }
        _followIndex?.Stop();
        CloseSettingsWindows();
        StopListeningToClipboard();
        _copies.CompleteAdding();
        _settingsFile?.Dispose();
        _ratesTimer?.Dispose();
        _tray?.Dispose();
        _messages?.Dispose();
        _apps?.Dispose();
        _icons?.Dispose();
        _copiedLine?.Close();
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
