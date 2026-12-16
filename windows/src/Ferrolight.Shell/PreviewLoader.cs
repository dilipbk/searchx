using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What fills the large part of the Preview.</summary>
public enum PreviewContent
{
    /// <summary>Left empty for a moment, so that a quick picture does not flash the icon first.</summary>
    NothingYet,
    /// <summary>The Result's icon or glyph, large.</summary>
    Icon,
    /// <summary>The picture Windows made of the file.</summary>
    Picture,
    /// <summary>The first lines of the file.</summary>
    Text,
}

/// <summary>
/// What the Preview shows of <paramref name="Result"/>: its content, the picture
/// or text that content is, and what was read of it; Details are null until read,
/// and for a Result that is no app, file or folder.
/// </summary>
public sealed record PreviewShown(Result Result, PreviewContent Content, BgraImage? Picture = null, string Text = "", PreviewRead? Details = null);

/// <summary>Where the Preview's work runs: the panel gives it threads and a clock, and the tests run it by hand.</summary>
public interface IPreviewWork
{
    /// <summary>Runs <paramref name="work"/> off the interface's thread, one read at a time, in order.</summary>
    void Read(Action work);

    /// <summary>Runs <paramref name="work"/> off the interface's thread, one picture at a time, in order, apart from the reads.</summary>
    void MakePicture(Action work);

    /// <summary>Runs <paramref name="act"/> on the interface's thread.</summary>
    void OnInterface(Action act);

    /// <summary>Runs <paramref name="act"/> on the interface's thread after <paramref name="delay"/>, unless stopped first.</summary>
    IDisposable After(TimeSpan delay, Action act);
}

/// <summary>
/// Loads what the Preview shows of the Result it is about (ADR 0012), as the
/// Mac's PreviewLoader: the core says which of text, a picture and an icon that
/// is and reads the text, and Windows makes the picture. Nothing is read on the
/// interface's thread; one read and one picture are made at a time, and one for
/// a Result no longer shown is skipped before it starts. Windows cannot cancel a
/// picture once asked, so one that arrives after the selection moved on, or
/// after two seconds, is discarded. Everything is forgotten when the panel hides.
/// Called on the interface's thread, which <see cref="Changed"/> is raised on.
/// </summary>
/// <param name="read">Reads a file or folder Result for its Preview, at its path; may throw.</param>
/// <param name="picture">Makes Windows' picture of the file at a path, fitting a size in pixels; null if it has none. May throw.</param>
/// <param name="work">Where the reads, pictures and timers run.</param>
public sealed class PreviewLoader(Func<Result, PreviewRead> read, Func<string, (int Width, int Height), BgraImage?> picture, IPreviewWork work)
{
    /// <summary>How long a file's picture place stays empty before its icon shows.</summary>
    public static readonly TimeSpan IconAfter = TimeSpan.FromMilliseconds(100);

    /// <summary>How long a picture is waited for before the icon stays.</summary>
    public static readonly TimeSpan GiveUpAfter = TimeSpan.FromSeconds(2);

    private readonly List<IDisposable> _timers = [];
    /// <summary>The number of the newest load: anything for an older one is skipped or discarded. Read off the interface's thread.</summary>
    private int _load;

    /// <summary>What the Preview shows now; null while it shows nothing.</summary>
    public PreviewShown? Shown { get; private set; }

    /// <summary>The size in pixels pictures are asked for at, for the monitor the panel is on.</summary>
    public (int Width, int Height) PicturePixels { get; set; } = PanelLayout.PicturePixels(1.0);

    /// <summary>What <see cref="Shown"/> holds changed.</summary>
    public event Action? Changed;

    /// <summary>
    /// The Preview is about <paramref name="result"/>, or nothing (null), as when
    /// the panel hides: starts loading what it shows, unless it is the Result
    /// already shown, and stops what loads for any other.
    /// </summary>
    public void Show(Result? result)
    {
        if (result is not null && Shown?.Result.IsSame(result) == true)
        {
            return;
        }
        foreach (var timer in _timers)
        {
            timer.Dispose();
        }
        _timers.Clear();
        var load = Interlocked.Increment(ref _load);
        if (result is null)
        {
            Set(null);
            return;
        }
        switch (result.Kind)
        {
            case Kind.File or Kind.Folder:
                Set(new PreviewShown(result, PreviewContent.NothingYet));
                _timers.Add(work.After(IconAfter, () =>
                {
                    if (IsNewest(load) && Shown is { Content: PreviewContent.NothingYet } shown)
                    {
                        Set(shown with { Content = PreviewContent.Icon });
                    }
                }));
                var path = result.Locator;
                work.Read(() =>
                {
                    if (!IsNewest(load))
                    {
                        return;
                    }
                    PreviewRead? found;
                    try
                    {
                        found = read(result);
                    }
                    catch (Exception)
                    {
                        found = null;
                    }
                    work.OnInterface(() => Arrived(load, path, found));
                });
                break;
            case Kind.App:
                Set(new PreviewShown(result, PreviewContent.Icon, Details: PreviewText.AppRead));
                break;
            default:
                Set(new PreviewShown(result, PreviewContent.Icon));
                break;
        }
    }

    private bool IsNewest(int load) => Volatile.Read(ref _load) == load;

    /// <summary>What was read of the file at <paramref name="path"/> arrived: null if it could not be.</summary>
    private void Arrived(int load, string path, PreviewRead? found)
    {
        if (!IsNewest(load) || Shown is not { } shown)
        {
            return;
        }
        if (found is null)
        {
            Set(shown with { Content = PreviewContent.Icon });
            return;
        }
        switch (found.Preview.Shows)
        {
            case PreviewShows.Text:
                Set(shown with { Content = PreviewContent.Text, Text = PreviewText.Start(found.Preview.Text), Details = found });
                break;
            case PreviewShows.Picture:
                Set(shown with { Details = found });
                MakePicture(load, path);
                break;
            default:
                Set(shown with { Content = PreviewContent.Icon, Details = found });
                break;
        }
    }

    /// <summary>Asks Windows for the picture of the file at <paramref name="path"/>; the icon stays if there is none, or it takes too long.</summary>
    private void MakePicture(int load, string path)
    {
        var givenUp = false;
        var pixels = PicturePixels;
        _timers.Add(work.After(GiveUpAfter, () =>
        {
            givenUp = true;
            if (IsNewest(load) && Shown is { Content: PreviewContent.NothingYet } shown)
            {
                Set(shown with { Content = PreviewContent.Icon });
            }
        }));
        work.MakePicture(() =>
        {
            if (!IsNewest(load))
            {
                return;
            }
            BgraImage? made;
            try
            {
                made = picture(path, pixels);
            }
            catch (Exception)
            {
                made = null;
            }
            work.OnInterface(() =>
            {
                // Windows cannot cancel it: one for a Result no longer shown, or too late, is dropped here.
                if (!IsNewest(load) || givenUp || Shown is not { } shown)
                {
                    return;
                }
                Set(made is BgraImage image
                    ? shown with { Content = PreviewContent.Picture, Picture = image }
                    : shown with { Content = PreviewContent.Icon });
            });
        });
    }

    private void Set(PreviewShown? shown)
    {
        if (Shown == shown)
        {
            return;
        }
        Shown = shown;
        Changed?.Invoke();
    }
}
