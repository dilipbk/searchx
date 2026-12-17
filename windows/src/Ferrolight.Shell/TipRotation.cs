using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// Which Tip the Preview shows, and when the next comes (ADR 0013). The core
/// keeps the Tips, their order and their words, and says which is next; this
/// only asks it at the right moments. The panel calls <see cref="Update"/>
/// each time it draws, saying whether the Preview has its place with nothing
/// selected: on entering that state a Tip shows at once, the next one the core
/// gives if this is the first time since the panel opened, else the one shown
/// before. While it stays so, the next Tip comes every 7 seconds, unless
/// Windows' animations are off: then it changes only when the panel opens
/// again. Hidden, or with a Result selected, no timer runs. Called on the
/// interface's thread, which <see cref="Changed"/> is raised on.
/// </summary>
/// <param name="next">Asks the core for the next Tip; may throw if it gives none.</param>
/// <param name="after">Runs an action on the interface's thread after a delay, unless stopped first.</param>
public sealed class TipRotation(Func<Tip> next, Func<TimeSpan, Action, IDisposable> after)
{
    /// <summary>How long each Tip shows before the next.</summary>
    public static readonly TimeSpan Period = TimeSpan.FromSeconds(FlickDrawing.Motion.TipPeriod);

    private IDisposable? _timer;
    /// <summary>The Tip last shown since the panel opened, kept while a Result is selected.</summary>
    private Tip? _kept;

    /// <summary>Whether Windows' animations are on now; read whenever a timer would start or fire.</summary>
    public Func<bool> AnimationsOn { get; set; } = () => true;

    /// <summary>The Tip the Preview shows now; null while it shows none.</summary>
    public Tip? Shown { get; private set; }

    /// <summary>Whether <see cref="Shown"/> came in on the 7-second change, and so changes in motion: Flick lowers the old sign and raises the new one. False when it shows at once.</summary>
    public bool ChangesInMotion { get; private set; }

    /// <summary>What <see cref="Shown"/> holds changed.</summary>
    public event Action? Changed;

    /// <summary>
    /// The panel was drawn: <paramref name="wanted"/> is whether the Preview has
    /// its place with no Result selected, so a Tip goes there.
    /// </summary>
    public void Update(bool wanted)
    {
        if (!wanted)
        {
            StopTimer();
            Show(null, inMotion: false);
            return;
        }
        if (Shown is not null)
        {
            return;
        }
        if (_kept is null)
        {
            try
            {
                _kept = next();
            }
            catch (InvalidOperationException)
            {
                // The core gave no Tip: the place stays empty, as before Tips.
                return;
            }
        }
        Show(_kept, inMotion: false);
        StartTimer();
    }

    /// <summary>The panel hid: the Tip goes and its timer stops; the next opening asks the core for the next.</summary>
    public void PanelHidden()
    {
        StopTimer();
        _kept = null;
        Show(null, inMotion: false);
    }

    private void StartTimer()
    {
        StopTimer();
        if (AnimationsOn())
        {
            _timer = after(Period, Tick);
        }
    }

    private void StopTimer()
    {
        _timer?.Dispose();
        _timer = null;
    }

    private void Tick()
    {
        _timer = null;
        if (Shown is null || !AnimationsOn())
        {
            return;
        }
        try
        {
            _kept = next();
        }
        catch (InvalidOperationException)
        {
            return;
        }
        Show(_kept, inMotion: true);
        StartTimer();
    }

    private void Show(Tip? tip, bool inMotion)
    {
        if (ReferenceEquals(tip, Shown))
        {
            return;
        }
        Shown = tip;
        ChangesInMotion = tip is not null && inMotion;
        Changed?.Invoke();
    }
}
