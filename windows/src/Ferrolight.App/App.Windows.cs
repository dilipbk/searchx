using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Dispatching;

namespace Ferrolight.App;

/// <summary>
/// The open windows of the other apps (ADR 0022), as on the Mac: read for the core, which
/// decides what is shown of them, brought to the front, closed and minimized. Their titles are
/// never logged or kept.
/// </summary>
public partial class App
{
    /// <summary>How long an app has to close a window before it is taken to be asking something.</summary>
    private static readonly TimeSpan ClosesWithin = TimeSpan.FromSeconds(1);

    /// <summary>How long a window has to be minimized before the list is read all the same.</summary>
    private static readonly TimeSpan MinimizesWithin = TimeSpan.FromMilliseconds(500);

    /// <summary>What the programs Start does not list call themselves, by their paths, as reading it opens the file.</summary>
    private readonly Dictionary<string, string?> _programNames = new(StringComparer.OrdinalIgnoreCase);

    /// <summary>Gives the core the windows there are now.</summary>
    private void ReadWindows()
    {
        var front = _panel is { IsShown: true } panel ? panel.ShownOver : ForegroundApp.Window;
        _core!.SetWindows(AppWindows.Listed(AppOf), (ulong)AppWindows.OwnerWindow(front));
    }

    /// <summary>Reads the windows once the panel is drawn, so that it is shown as soon as before.</summary>
    private void ReadWindowsOnceShown() => _dispatcher?.TryEnqueue(DispatcherQueuePriority.Low, () =>
    {
        if (_panel is { IsShown: true })
        {
            ReadWindows();
            _model!.WindowsRead();
        }
    });

    /// <summary>The name of a window's app and where its icon is: Start's, or its program's when Start has none.</summary>
    private (string Name, string Locator) AppOf(WindowOwner owner)
    {
        if (AppWindowRules.AppOf(owner, AppList.Entries) is { } listed)
        {
            return (listed.Name, listed.Aumid);
        }
        if (owner.Program is not string program)
        {
            return ("", "");
        }
        if (!_programNames.TryGetValue(program, out var description))
        {
            _programNames[program] = description = Description(program);
        }
        return (SourceAppName.For(program, listed: null, description), program);
    }

    /// <summary>
    /// The open windows' hotkey: the panel with them listed. They are read first, so that the
    /// first is the one before the current and Enter can be pressed at once.
    /// </summary>
    internal void ShowWindows()
    {
        ReadWindows();
        _model!.ShowWindows();
        _panel!.ShowPanel(selectsQuery: false);
    }

    private static bool BringForward(ulong id)
    {
        var window = (nint)id;
        if (!AppWindows.IsOpen(window))
        {
            return false;
        }
        if (!AppWindows.BringToFront(window))
        {
            Log.Error("Windows did not let an open window be brought to the front.");
        }
        return true;
    }

    private async void CloseWindow(ulong id, Action<bool> answered)
    {
        var window = (nint)id;
        AppWindows.Close(window);
        var closed = await IsSoWithin(ClosesWithin, () => !AppWindows.IsOpen(window));
        if (closed)
        {
            ReadWindows();
        }
        answered(closed);
    }

    private async void MinimizeWindow(ulong id, Action then)
    {
        var window = (nint)id;
        AppWindows.Minimise(window);
        await IsSoWithin(MinimizesWithin, () => AppWindows.IsMinimised(window));
        ReadWindows();
        then();
    }

    /// <summary>Looks again and again whether <paramref name="isSo"/>, for at most <paramref name="time"/>.</summary>
    private static async Task<bool> IsSoWithin(TimeSpan time, Func<bool> isSo)
    {
        for (var until = DateTime.UtcNow + time; !isSo();)
        {
            if (DateTime.UtcNow >= until)
            {
                return false;
            }
            await Task.Delay(30);
        }
        return true;
    }
}
