using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>
/// One Ferrolight per Windows session. The first to start holds a named mutex
/// for as long as it runs; one started after it finds the first's message
/// window, asks it to show its panel, lets it come to the front, and ends, so
/// there is never a second icon, nor a menu saying Alt+Space is taken by what
/// is only Ferrolight itself.
/// </summary>
public sealed class SingleInstance : IDisposable
{
    // The app's identifier, in this session's namespace: another person signed in has their own.
    private const string MutexName = @"Local\io.github.dilipbk.ferrolight";

    private readonly Mutex _mutex;

    private SingleInstance(Mutex mutex) => _mutex = mutex;

    /// <summary>Claims Ferrolight for this session, for as long as the claim is kept; null when another Ferrolight already has it.</summary>
    public static SingleInstance? Claim()
    {
        var mutex = new Mutex(initiallyOwned: false, MutexName, out var createdNew);
        if (createdNew)
        {
            return new SingleInstance(mutex);
        }
        mutex.Dispose();
        return null;
    }

    /// <summary>Asks the Ferrolight already running to show its panel. False when it could not be found, as just as it starts.</summary>
    public static bool ShowRunningPanel()
    {
        var window = PInvoke.FindWindow(MessageWindow.ClassName, null);
        if (window.IsNull)
        {
            return false;
        }
        PInvoke.GetWindowThreadProcessId(window, out var processId);
        // This copy was started by the person, so it may hand the front of the screen on.
        PInvoke.AllowSetForegroundWindow(processId);
        return PInvoke.PostMessage(window, Messages.ShowPanel, default, default);
    }

    public void Dispose() => _mutex.Dispose();
}
