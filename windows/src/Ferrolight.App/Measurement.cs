using System.Diagnostics;
using System.Globalization;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// <c>Ferrolight.exe --measure</c>: the app's own speed, memory and idle numbers,
/// taken inside the real app with the real panel, search model and core, over a
/// folder tree made for it, as the Mac's PerformanceMeasurement takes them.
/// Started only by that argument (scripts/measure-windows.ps1 passes it); a
/// normal launch never builds one. See docs/PERFORMANCE.md for what each number means.
///
/// It needs no permission. It does what the hotkey's handler does (toggles the
/// panel), timed from there, and types each key through Windows' own input
/// queue, only while the panel is in front, timed until the frame with the new
/// Results is ready and until the desktop is next composed with it.
///
/// It reads and writes only inside its workspace, never the person's data
/// folder, settings, clipboard or Run key. It registers no hotkey and adds no
/// icon to the notification area. It makes no network request: the
/// exchange-rate download is turned off in its own settings and never started,
/// and the connections it holds at the end are counted in the report.
/// </summary>
internal sealed class Measurement
{
    private readonly MeasureOptions _options;
    private readonly Dictionary<string, string> _values = [];
    private CoreLibrary _core = null!;
    private SearchModel _model = null!;
    private PanelWindow _panel = null!;
    private uint _mainThread;

    private Measurement(MeasureOptions options) => _options = options;

    /// <summary>A line of what it is doing, to standard output, which the script relays as it is written.</summary>
    internal static void Print(string line)
    {
        Console.Out.WriteLine(line);
        Console.Out.Flush();
    }

    private sealed class Failure(string message) : Exception(message);

    /// <summary>Writes the tree the options ask for into its workspace; returns the exit status.</summary>
    internal static int WriteTree(MeasureOptions options)
    {
        var clock = Stopwatch.StartNew();
        try
        {
            var folders = SyntheticTree.DefaultFolders(options.Files);
            SyntheticTree.Write(options.Tree, options.Files, folders);
            Print(string.Create(CultureInfo.InvariantCulture, $"wrote {options.Files} files in {folders} folders at {options.Tree} in {clock.Elapsed.TotalSeconds:0.0} s"));
            return 0;
        }
        catch (Exception exception)
        {
            Print($"measure failed: {exception.Message}");
            return 1;
        }
    }

    /// <summary>Takes every measurement, prints the values and the report, writes the report if asked, and ends the app with its status.</summary>
    internal static async Task RunAsync(MeasureOptions options)
    {
        var measurement = new Measurement(options);
        int status;
        KeepAwake.Start();
        try
        {
            status = await measurement.RunCoreAsync();
        }
        catch (Exception exception)
        {
            Print($"measure failed: {(exception is Failure ? exception.Message : exception.ToString())}");
            status = 1;
        }
        KeepAwake.Stop();
        Environment.Exit(status);
    }

    private async Task<int> RunCoreAsync()
    {
        _mainThread = Foreground.CurrentThreadId;
        // Let the app finish launching before anything is shown.
        await Task.Delay(500);
        await PrepareAsync();
        await IndexAsync();
        await Task.Delay(2000);
        await ShowAndTypeAsync();
        await IdleAsync();
        _values["app.network_connections"] = NetworkConnections.CountFor(Environment.ProcessId).ToString(CultureInfo.InvariantCulture);

        foreach (var path in _options.Includes)
        {
            string text;
            try
            {
                text = await File.ReadAllTextAsync(path);
            }
            catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
            {
                throw new Failure($"could not read {path}: {exception.Message}");
            }
            foreach (var (key, value) in PerformanceReport.MeasureLines(text))
            {
                _values.TryAdd(key, value);
            }
        }
        foreach (var key in _values.Keys.Order(StringComparer.Ordinal))
        {
            Print($"measure: {key}={_values[key]}");
        }
        var markdown = new PerformanceReport(_values).Markdown();
        Print("");
        Print(markdown);
        if (_options.Report is string report)
        {
            try
            {
                await File.WriteAllTextAsync(report, markdown);
            }
            catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
            {
                throw new Failure($"could not write {report}: {exception.Message}");
            }
        }
        return 0;
    }

    /// <summary>
    /// A core of its own, keeping its data in the workspace and indexing only the
    /// tree, as a person would by choosing the folders to index; the Settings
    /// pages, Commands and region as the app gives them; Start's apps read once;
    /// and the panel, with the icons a normal launch shows.
    /// </summary>
    private async Task PrepareAsync()
    {
        if (!Directory.Exists(_options.Tree))
        {
            throw new Failure($"{_options.Tree} is missing; write it first with --measure --write-tree");
        }
        Directory.CreateDirectory(_options.Data);
        _core = new CoreLibrary();
        if (!_core.SetDataDirectory(_options.Data))
        {
            throw new Failure($"the core would not use {_options.Data} for its data");
        }
        foreach (var (key, outcome) in new[]
        {
            (SettingKeys.DownloadExchangeRates, _core.SetSetting(SettingKeys.DownloadExchangeRates, false)),
            (SettingKeys.IndexedFolders, _core.SetSetting(SettingKeys.IndexedFolders, new[] { _options.Tree })),
        })
        {
            if (outcome != SetSettingOutcome.Saved)
            {
                throw new Failure($"could not set {key}: {outcome}");
            }
        }
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        _core.ReplaceItems(Kind.Command, SystemCommands.Items);
        _core.SetRegion(Region.Code());
        _core.ReplaceItems(Kind.App, AppRules.Select(await AppsFolder.ReadAsync()));

        _model = new SearchModel(_core, _ => { }, () => _panel?.HidePanel(), _ => true);
        _panel = new PanelWindow(_model)
        {
            Icons = new Icons(),
            FoldersWithOwnIcons = KnownFolders.WithOwnIcons(),
        };
        _model.Edit("");
    }

    /// <summary>Indexes the tree from scratch, as the app does at first launch, and waits until the whole of it has been read.</summary>
    private async Task IndexAsync()
    {
        var clock = Stopwatch.StartNew();
        // The tree stands for the user folder too, so nothing can name the real one.
        var outcome = await Task.Run(() => _core.IndexFolders(_options.Tree, _options.Data));
        if (outcome != IndexFolderOutcome.Started)
        {
            throw new Failure($"indexing {_options.Tree} did not start: {outcome}");
        }
        while (_core.IndexStatus().State != IndexState.Watching)
        {
            if (clock.Elapsed > TimeSpan.FromMinutes(30))
            {
                throw new Failure($"the index was not done after 30 minutes: {_core.IndexStatus()}");
            }
            await Task.Delay(50);
        }
        var seconds = clock.Elapsed.TotalSeconds;
        var status = _core.IndexStatus();
        if (status.Files != (ulong)_options.Files)
        {
            throw new Failure($"the index holds {status.Files} files, not the {_options.Files} written");
        }
        _values["app.index_files"] = status.Files.ToString(CultureInfo.InvariantCulture);
        _values["app.index_folders"] = status.Folders.ToString(CultureInfo.InvariantCulture);
        _values["app.index_seconds"] = seconds.ToString("F2", CultureInfo.InvariantCulture);
        Print(string.Create(CultureInfo.InvariantCulture, $"indexed {status.Files} files and {status.Folders} folders in {seconds:0.0} s"));
    }

    private static double Milliseconds(long from, long to) => Stopwatch.GetElapsedTime(from, to).TotalMilliseconds;

    /// <summary>
    /// When the frame with everything changed so far is ready and handed to
    /// Windows: after WinUI next renders. Null if it does not within a second,
    /// as when nothing changed that needs drawing.
    /// </summary>
    private static async Task<long?> FrameReadyAsync()
    {
        var ready = new TaskCompletionSource<long>();
        EventHandler<RenderedEventArgs> rendered = (_, _) => ready.TrySetResult(Stopwatch.GetTimestamp());
        CompositionTarget.Rendered += rendered;
        try
        {
            var done = await Task.WhenAny(ready.Task, Task.Delay(1000));
            return done == ready.Task ? ready.Task.Result : null;
        }
        finally
        {
            CompositionTarget.Rendered -= rendered;
        }
    }

    /// <summary>When the screen shows a frame handed to Windows by now: the desktop's next composition. Null without one within a second.</summary>
    private static async Task<long?> NextRefreshAsync()
    {
        var refresh = Task.Run(DisplayTiming.WaitForNextRefresh);
        var done = await Task.WhenAny(refresh, Task.Delay(1000));
        return done == refresh ? refresh.Result : null;
    }

    /// <summary>The program whose window is in front, by its name, for saying what took the keyboard.</summary>
    private static string InFront()
    {
        var id = Foreground.ProcessId;
        if (id == 0)
        {
            return "no window";
        }
        if (id == Environment.ProcessId)
        {
            return "another of Ferrolight's windows";
        }
        try
        {
            using var process = Process.GetProcessById(id);
            return process.ProcessName;
        }
        catch (ArgumentException)
        {
            return "a program that has ended";
        }
    }

    /// <summary>The panel is in front, so a key pressed now goes to it and to no other app.</summary>
    private bool PanelHasTheKeyboard => _panel.IsShown && WindowStyle.IsInFront(_panel.Handle);

    /// <summary>
    /// Shows the panel <see cref="MeasureOptions.Runs"/> times as the hotkey
    /// does, each time typing one of the Queries into it a key at a time, then
    /// hides it.
    /// </summary>
    private async Task ShowAndTypeAsync()
    {
        var hotkeyFrame = new List<double>();
        var hotkeyScreen = new List<double>();
        var hotkeyWindows = new List<double>();
        var keyFrame = new List<double>();
        var keyScreen = new List<double>();
        var keySplit = new List<KeystrokeTiming>();
        double resizeMilliseconds = 0;
        var resizes = 0;
        _panel.Resizing = resize =>
        {
            var started = Stopwatch.GetTimestamp();
            resize();
            resizeMilliseconds += Milliseconds(started, Stopwatch.GetTimestamp());
            resizes++;
        };
        long? windowsShowedPanelAt = null;
        global::Windows.Foundation.TypedEventHandler<object, WindowVisibilityChangedEventArgs> visibility = (_, args) =>
        {
            if (args.Visible)
            {
                windowsShowedPanelAt ??= Stopwatch.GetTimestamp();
            }
        };
        _panel.VisibilityChanged += visibility;
        try
        {
            Print(MeasureProgress.Showing(_options.Runs));
            for (var run = 0; run < _options.Runs; run++)
            {
                if (_panel.IsShown)
                {
                    throw new Failure("the panel was already showing");
                }
                // Input from this process that no app acts on, so Windows lets it bring the panel to the
                // front as it lets the app that received the hotkey. Before the time is taken.
                Keyboard.NudgePointer();
                windowsShowedPanelAt = null;
                // The hotkey: what its handler does, timed from the handler.
                var pressed = Stopwatch.GetTimestamp();
                _panel.Toggle();
                if (!_panel.IsShown)
                {
                    throw new Failure("the panel did not show");
                }
                if (await FrameReadyAsync() is long frame)
                {
                    hotkeyFrame.Add(Milliseconds(pressed, frame));
                    if (await NextRefreshAsync() is long screen)
                    {
                        hotkeyScreen.Add(Milliseconds(pressed, screen));
                    }
                }
                var shownBy = Stopwatch.GetTimestamp() + Stopwatch.Frequency;
                while (windowsShowedPanelAt is null && Stopwatch.GetTimestamp() < shownBy)
                {
                    await Task.Delay(1);
                }
                if (windowsShowedPanelAt is long shown)
                {
                    hotkeyWindows.Add(Milliseconds(pressed, shown));
                }
                await Task.Delay(150);

                // The Query, a key at a time.
                var query = MeasureQueries.All[run % MeasureQueries.All.Length];
                var typed = "";
                foreach (var character in query)
                {
                    if (!PanelHasTheKeyboard)
                    {
                        throw new Failure($"the panel was hidden or lost the keyboard while typing (run {run + 1}, before \"{character}\" of \"{query}\"; "
                            + $"the panel {(_panel.IsShown ? "was shown" : "was hidden")}, and {InFront()} was in front): something else took it. Leave the PC alone while it measures.");
                    }
                    typed += character;
                    resizeMilliseconds = 0;
                    resizes = 0;
                    var expected = typed;
                    var handled = new TaskCompletionSource<long>();
                    Action changed = () =>
                    {
                        if (_model.Query == expected)
                        {
                            handled.TrySetResult(Stopwatch.GetTimestamp());
                        }
                    };
                    _model.Changed += changed;
                    long started;
                    try
                    {
                        started = Stopwatch.GetTimestamp();
                        Keyboard.Type(character.ToString());
                        if (await Task.WhenAny(handled.Task, Task.Delay(2000)) != handled.Task)
                        {
                            throw new Failure($"typing \"{character}\" left \"{_model.Query}\" as the Query, not \"{expected}\"");
                        }
                    }
                    finally
                    {
                        _model.Changed -= changed;
                    }
                    if (await FrameReadyAsync() is not long keyReady)
                    {
                        // Nothing was drawn for this key; it is not timed.
                        await Task.Delay(80);
                        continue;
                    }
                    var (resized, resizeCount) = (resizeMilliseconds, resizes);
                    keyFrame.Add(Milliseconds(started, keyReady));
                    if (await NextRefreshAsync() is long keyScreenAt)
                    {
                        keyScreen.Add(Milliseconds(started, keyScreenAt));
                    }
                    // The core's share of the key: the same search again, once the frame is on screen, so it delays nothing that was timed.
                    var searchStarted = Stopwatch.GetTimestamp();
                    _ = _core.Search(expected, SearchModel.ResultLimit);
                    keySplit.Add(new KeystrokeTiming(
                        Milliseconds(started, keyReady), Milliseconds(searchStarted, Stopwatch.GetTimestamp()),
                        resized, resizeCount, Milliseconds(started, handled.Task.Result)));
                    await Task.Delay(80);
                }
                await Task.Delay(200);
                _panel.HidePanel();
                if (MeasureProgress.Shown(run + 1, _options.Runs) is string line)
                {
                    Print(line);
                }
                await Task.Delay(300);
            }
        }
        finally
        {
            _panel.VisibilityChanged -= visibility;
            _panel.Resizing = resize => resize();
        }

        if (LatencySummary.Of(hotkeyFrame) is not { } frames || LatencySummary.Of(keyFrame) is not { } keys)
        {
            throw new Failure("nothing was timed: WinUI never said a frame was drawn");
        }
        Merge(frames.Values("app.hotkey_frame_ms"));
        Merge(keys.Values("app.keystroke_frame_ms"));
        if (KeystrokeSplit.Of(keySplit) is { } split)
        {
            Merge(split.Values("app.keystroke_split"));
        }
        // With no desktop composed (a locked screen, a session with no display), these are left out
        // and the report says they were not measured.
        if (LatencySummary.Of(hotkeyScreen) is { } toScreen)
        {
            Merge(toScreen.Values("app.hotkey_screen_ms"));
        }
        else
        {
            Print("note: the desktop was never composed; the times to the screen were not measured");
        }
        if (LatencySummary.Of(keyScreen) is { } keysOnScreen)
        {
            Merge(keysOnScreen.Values("app.keystroke_screen_ms"));
        }
        if (LatencySummary.Of(hotkeyWindows) is { } windows)
        {
            Merge(windows.Values("app.hotkey_windows_ms"));
        }
        _values["app.runs"] = _options.Runs.ToString(CultureInfo.InvariantCulture);
        if (DisplayTiming.RefreshRate() is int hz)
        {
            _values["app.display_hz"] = hz.ToString(CultureInfo.InvariantCulture);
        }
        _values["app.display_scale"] = Monitors.UnderPointer().Scale.ToString("0.##", CultureInfo.InvariantCulture);
    }

    private void Merge(Dictionary<string, string> values)
    {
        foreach (var (key, value) in values)
        {
            _values[key] = value;
        }
    }

    /// <summary>
    /// The memory in use, and the processor time used while hidden: once as the
    /// app is by default, and once listening to the clipboard as it does when a
    /// clipboard history is kept. Windows tells a listening window of each copy,
    /// so nothing looks at the clipboard meanwhile, and nothing on it is read.
    /// </summary>
    private async Task IdleAsync()
    {
        await Task.Delay(5000);
        var peak = Reading();
        Print(MeasureProgress.Idle(1, _options.IdleSeconds, listeningToClipboard: false, DateTimeOffset.Now, TimeZoneInfo.Local));
        var (quiet, quietThreads) = await IdleReadingAsync();
        _values["app.idle_processor_ms"] = quiet.ToString("F1", CultureInfo.InvariantCulture);
        _values["app.idle_threads"] = quietThreads.Value;

        if (!ClipboardContent.Listen(_panel.Handle))
        {
            throw new Failure("Windows would not tell the panel of changes to the clipboard");
        }
        try
        {
            await Task.Delay(2000);
            Print(MeasureProgress.Idle(2, _options.IdleSeconds, listeningToClipboard: true, DateTimeOffset.Now, TimeZoneInfo.Local));
            var (listening, listeningThreads) = await IdleReadingAsync();
            _values["app.idle_clipboard_processor_ms"] = listening.ToString("F1", CultureInfo.InvariantCulture);
            _values["app.idle_clipboard_threads"] = listeningThreads.Value;
        }
        finally
        {
            ClipboardContent.StopListening(_panel.Handle);
        }
        _values["app.idle_seconds"] = _options.IdleSeconds.ToString(CultureInfo.InvariantCulture);

        var after = Reading();
        if (after.CommitBytes > peak.CommitBytes)
        {
            peak = after;
        }
        _values["app.memory_commit_mb"] = (peak.CommitBytes / 1_048_576.0).ToString("F1", CultureInfo.InvariantCulture);
        _values["app.memory_private_working_set_mb"] = (peak.PrivateWorkingSetBytes / 1_048_576.0).ToString("F1", CultureInfo.InvariantCulture);
        _values["app.memory_working_set_mb"] = (peak.WorkingSetBytes / 1_048_576.0).ToString("F1", CultureInfo.InvariantCulture);
    }

    private static ProcessUsage Reading() => ProcessUsage.Current() ?? throw new Failure("Windows would not say what the app uses");

    /// <summary>The processor time over the idle reading's seconds of doing nothing, and which threads used it.</summary>
    private async Task<(double Milliseconds, ThreadSplit Threads)> IdleReadingAsync()
    {
        var before = Reading();
        var threadsBefore = ThreadUsages.All(_mainThread);
        await Task.Delay(TimeSpan.FromSeconds(_options.IdleSeconds));
        var threadsAfter = ThreadUsages.All(_mainThread);
        var after = Reading();
        var milliseconds = (after.ProcessorSeconds - before.ProcessorSeconds) * 1000;
        return (milliseconds, new ThreadSplit(threadsBefore, threadsAfter, milliseconds));
    }
}
