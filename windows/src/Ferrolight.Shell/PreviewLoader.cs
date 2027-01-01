using System.Globalization;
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
    /// <summary>The start of a file, a copied text or a Snippet, whole, or the names of several copied files, scrolled in place.</summary>
    Text,
    /// <summary>A copied colour, over each way it is written.</summary>
    Colour,
}

/// <summary>
/// What the Preview shows of <paramref name="Result"/>: its content, the picture
/// or text that content is, and what was read of it; Details are null until read,
/// and for a Result that is no app, file or folder. For a clipboard entry (ADR
/// 0016), <paramref name="Heading"/> says what it is, empty until it is read, and
/// <paramref name="File"/> is the one file, folder or app it holds, if it does.
/// <paramref name="Code"/> is what of the text is drawn in the colours of code (ADR 0018).
/// </summary>
public sealed record PreviewShown(Result Result, PreviewContent Content, BgraImage? Picture = null, string Text = "", PreviewRead? Details = null,
    string Heading = "", Result? File = null, IReadOnlyList<CodePart>? Code = null)
{
    /// <summary>Whether its text is drawn in the fixed-width font: a file's, and copied code.</summary>
    public bool IsFixedWidth => Details is not null || Result.Entry?.Type == EntryType.Code;
}

/// <summary>Where the Preview's work runs: the panel gives it threads and a clock, and the tests run it by hand.</summary>
public interface IPreviewWork
{
    /// <summary>Runs <paramref name="work"/> off the interface's thread, one read at a time, in order.</summary>
    void Read(Action work);

    /// <summary>Runs <paramref name="work"/> off the interface's thread, one clipboard entry at a time, in order, apart from the reads, so that a disk that does not answer holds up no copied text.</summary>
    void ReadCopy(Action work);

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
/// <param name="copied">Reads a clipboard entry, whole, by its id; null if it is gone. May throw.</param>
/// <param name="image">Makes a picture of a copied image's bytes, fitting a size in pixels; null if it cannot. May throw.</param>
/// <param name="snippet">The whole text of a Snippet, its date and time filled in, which the core holds; null if it is gone.</param>
public sealed class PreviewLoader(Func<Result, PreviewRead> read, Func<string, (int Width, int Height), BgraImage?> picture, IPreviewWork work,
    Func<long, Copied?> copied, Func<byte[], (int Width, int Height), BgraImage?> image, Func<Result, string?> snippet)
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
            case var _ when ResultText.NamesGoneItem(result):
                Set(new PreviewShown(result, PreviewContent.Icon));
                break;
            case Kind.File or Kind.Folder:
                ShowNothingYet(result, load);
                ReadFile(load, result);
                break;
            // Its row holds the colour, so there is nothing to read.
            case Kind.Clipboard when result.Entry is { Type: EntryType.Colour }:
                Set(new PreviewShown(result, PreviewContent.Colour, Heading: "Color"));
                break;
            case Kind.Clipboard when result.Entry is { } entry:
                if (entry.Content == ContentKind.Image)
                {
                    // Its row's small picture, until the large one is made.
                    Set(new PreviewShown(result, PreviewContent.Icon));
                }
                else
                {
                    ShowNothingYet(result, load);
                }
                work.ReadCopy(() => ReadCopied(load, entry));
                break;
            case Kind.Snippet when result.IsChoosable && snippet(result) is { } text:
                Set(new PreviewShown(result, PreviewContent.Text, Text: text));
                break;
            case Kind.App:
                Set(new PreviewShown(result, PreviewContent.Icon, Details: PreviewText.AppRead));
                break;
            default:
                Set(new PreviewShown(result, PreviewContent.Icon));
                break;
        }
    }

    /// <summary>Leaves the place empty for a moment, then shows the icon if nothing was read by then.</summary>
    private void ShowNothingYet(Result result, int load)
    {
        Set(new PreviewShown(result, PreviewContent.NothingYet));
        _timers.Add(work.After(IconAfter, () =>
        {
            if (IsNewest(load) && Shown is { Content: PreviewContent.NothingYet } shown)
            {
                Set(shown with { Content = PreviewContent.Icon });
            }
        }));
    }

    private void ReadFile(int load, Result file) => work.Read(() =>
    {
        if (IsNewest(load))
        {
            var found = Try(() => read(file));
            var code = found?.Preview is { Shows: PreviewShows.Text } preview ? Try(() => Core.ReadCode(preview.Text, file.Locator)) : null;
            work.OnInterface(() => Arrived(load, file.Locator, found, code));
        }
    });

    /// <summary>What <paramref name="get"/> gives; null if it throws.</summary>
    private static T? Try<T>(Func<T?> get)
    {
        try
        {
            return get();
        }
        catch (Exception)
        {
            return default;
        }
    }

    /// <summary>Reads clipboard entry <paramref name="entry"/>, off the interface's thread, then the one file it holds, if it does.</summary>
    private void ReadCopied(int load, ClipboardEntry entry)
    {
        if (!IsNewest(load))
        {
            return;
        }
        var whole = Try(() => copied(entry.Id));
        var heading = whole is null ? "" : PreviewText.Heading(whole, entry.Type, CultureInfo.CurrentCulture);
        if (whole?.Paths is [var path])
        {
            var file = new Result(heading, path, entry.Type == EntryType.Folder ? Kind.Folder : Kind.File, Tier.None);
            work.OnInterface(() =>
            {
                if (IsNewest(load) && Shown is { } shown)
                {
                    Set(shown with { Heading = heading, File = file });
                    ReadFile(load, file);
                }
            });
            return;
        }
        var code = entry.Type == EntryType.Code && whole is not null ? Try(() => Core.ReadCode(whole.Text, null)) : null;
        work.OnInterface(() =>
        {
            if (!IsNewest(load) || Shown is not { } shown)
            {
                return;
            }
            switch (whole)
            {
                case { Content: ContentKind.Text or ContentKind.RichText }:
                    Set(shown with { Content = PreviewContent.Text, Text = whole.Text, Heading = heading, Code = code });
                    break;
                case { Content: ContentKind.Files }:
                    Set(shown with { Content = PreviewContent.Text, Text = string.Join('\n', whole.Paths.Select(PreviewText.NameOf)), Heading = heading });
                    break;
                case { Image: byte[] bytes }:
                    Set(shown with { Heading = heading });
                    MakePicture(load, pixels => image(bytes, pixels));
                    break;
                default:
                    Set(shown with { Content = PreviewContent.Icon });
                    break;
            }
        });
    }

    private bool IsNewest(int load) => Volatile.Read(ref _load) == load;

    /// <summary>What was read of the file at <paramref name="path"/> arrived, null if it could not be, with what of its text is <paramref name="code"/>.</summary>
    private void Arrived(int load, string path, PreviewRead? found, IReadOnlyList<CodePart>? code)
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
                Set(shown with { Content = PreviewContent.Text, Text = found.Preview.Text, Details = found, Code = code });
                break;
            case PreviewShows.Picture:
                Set(shown with { Details = found });
                MakePicture(load, pixels => picture(path, pixels));
                break;
            default:
                Set(shown with { Content = PreviewContent.Icon, Details = found });
                break;
        }
    }

    /// <summary>Has <paramref name="make"/> make the picture; the icon stays if there is none, or it takes too long.</summary>
    private void MakePicture(int load, Func<(int Width, int Height), BgraImage?> make)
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
            var made = Try(() => make(pixels));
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
