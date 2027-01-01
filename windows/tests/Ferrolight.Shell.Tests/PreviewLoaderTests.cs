using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// What the Preview shows of the Result it is about, and when (ADR 0012): the
/// core reads, Windows makes pictures, each off the interface's thread, and
/// what arrives for a Result no longer shown is discarded, as Windows cannot
/// cancel it. Run here by hand, step by step.
/// </summary>
public sealed class PreviewLoaderTests
{
    private static readonly DateTimeOffset Modified = new(2026, 12, 13, 9, 41, 0, TimeSpan.Zero);
    private static readonly BgraImage Photo = new(new byte[4 * 4 * 4], 4, 4);

    private readonly ManualWork _work = new();
    private readonly Dictionary<string, Preview> _files = [];
    private readonly List<string> _readPaths = [], _picturePaths = [];
    private readonly Dictionary<string, BgraImage?> _pictures = [];
    private readonly Dictionary<long, Copied> _copies = [];
    private (int, int)? _imagePixels;
    private readonly PreviewLoader _loader;
    private int _changes;

    public PreviewLoaderTests()
    {
        _files[@"C:\me\photo.png"] = new Preview(PreviewShows.Picture, "", 1536, Modified);
        _files[@"C:\me\other.png"] = new Preview(PreviewShows.Picture, "", 2048, Modified);
        _files[@"C:\me\plan.md"] = new Preview(PreviewShows.Text, "# Plan\nBook early.", 20, Modified);
        _files[@"C:\me\Trip"] = new Preview(PreviewShows.Icon, "", null, Modified);
        _pictures[@"C:\me\photo.png"] = Photo;
        _pictures[@"C:\me\other.png"] = Photo;
        _loader = new PreviewLoader(Read, MakePicture, _work, id => _copies.GetValueOrDefault(id), (_, pixels) => { _imagePixels = pixels; return Photo; },
            snippet => snippet.Name == "Gone" ? null : $"the text of {snippet.Locator}");
        _loader.Changed += () => _changes++;
    }

    private PreviewRead Read(Result result)
    {
        var path = result.Locator;
        _readPaths.Add(path);
        return _files.TryGetValue(path, out var preview) ? new PreviewRead(preview, "PNG File") : throw new FileNotFoundException(path);
    }

    private BgraImage? MakePicture(string path, (int Width, int Height) pixels)
    {
        _picturePaths.Add(path);
        return _pictures.GetValueOrDefault(path);
    }

    private static Result File(string path) => new(Path.GetFileName(path.Replace('\\', '/')), path, Kind.File, Tier.ExactName);

    private static Result Folder(string path) => new(Path.GetFileName(path.Replace('\\', '/')), path, Kind.Folder, Tier.ExactName);

    [Fact]
    public void A_snippet_shows_its_text_at_once_and_a_notice_or_one_that_is_gone_its_icon()
    {
        var snippet = new Result("Address", "Address", Kind.Snippet, Tier.ExactName, Note: "12 Example Street");

        _loader.Show(snippet);

        Assert.Equal((PreviewContent.Text, "the text of Address"), (_loader.Shown!.Content, _loader.Shown.Text));
        Assert.False(_loader.Shown.IsFixedWidth);
        _loader.Show(snippet with { Name = "Gone", Locator = "Gone" });
        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        _loader.Show(new Result("No Snippets yet", "", Kind.Snippet, Tier.None, Note: "Add one in Settings", IsChoosable: false));
        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
    }

    [Fact]
    public void A_file_s_picture_place_is_empty_at_first_then_shows_its_icon_after_a_tenth_of_a_second()
    {
        _loader.Show(File(@"C:\me\photo.png"));

        Assert.Equal(PreviewContent.NothingYet, _loader.Shown!.Content);
        Assert.Null(_loader.Shown.Details);
        _work.Advance(TimeSpan.FromMilliseconds(99));
        Assert.Equal(PreviewContent.NothingYet, _loader.Shown.Content);
        _work.Advance(TimeSpan.FromMilliseconds(1));
        Assert.Equal(PreviewContent.Icon, _loader.Shown.Content);
    }

    [Fact]
    public void Nothing_is_read_on_the_interface_s_thread()
    {
        _loader.Show(File(@"C:\me\plan.md"));

        Assert.Empty(_readPaths);
        _work.RunReads();
        Assert.Equal([@"C:\me\plan.md"], _readPaths);
        Assert.Null(_loader.Shown!.Details);
        _work.RunInterface();
        Assert.NotNull(_loader.Shown.Details);
    }

    [Fact]
    public void A_text_shows_its_start_and_its_details()
    {
        _loader.Show(File(@"C:\me\plan.md"));
        _work.RunAll();

        Assert.Equal(PreviewContent.Text, _loader.Shown!.Content);
        Assert.Equal("# Plan\nBook early.", _loader.Shown.Text);
        Assert.True(_loader.Shown.IsFixedWidth);
        Assert.Equal(20UL, _loader.Shown.Details!.Preview.Size);
        Assert.Empty(_picturePaths);
    }

    [Fact]
    public void A_quick_picture_shows_without_the_icon_first()
    {
        _loader.Show(File(@"C:\me\photo.png"));
        _work.RunAll();

        Assert.Equal(PreviewContent.Picture, _loader.Shown!.Content);
        Assert.Equal(Photo, _loader.Shown.Picture);
        Assert.Equal([@"C:\me\photo.png"], _picturePaths);
    }

    [Fact]
    public void The_picture_is_asked_for_at_the_size_given()
    {
        (int, int)? asked = null;
        var loader = new PreviewLoader(Read, (_, pixels) => { asked = pixels; return Photo; }, _work, _ => null, (_, _) => null, _ => null) { PicturePixels = (616, 528) };

        loader.Show(File(@"C:\me\photo.png"));
        _work.RunAll();

        Assert.Equal((616, 528), asked);
    }

    [Fact]
    public void A_file_windows_has_no_picture_of_shows_its_icon()
    {
        _pictures[@"C:\me\photo.png"] = null;

        _loader.Show(File(@"C:\me\photo.png"));
        _work.RunAll();

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
    }

    [Fact]
    public void A_picture_taking_over_two_seconds_leaves_the_icon_and_is_discarded_when_it_comes()
    {
        _loader.Show(File(@"C:\me\photo.png"));
        _work.RunReads();
        _work.RunInterface();

        _work.Advance(TimeSpan.FromSeconds(2));
        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        _work.RunPictures();
        _work.RunInterface();
        Assert.Equal(PreviewContent.Icon, _loader.Shown.Content);
        Assert.Null(_loader.Shown.Picture);
    }

    [Fact]
    public void A_picture_that_arrives_after_the_selection_moved_on_is_discarded()
    {
        _loader.Show(File(@"C:\me\photo.png"));
        _work.RunReads();
        _work.RunInterface();
        _work.RunPictures();

        _loader.Show(File(@"C:\me\plan.md"));
        _work.RunInterface();

        Assert.Equal(@"C:\me\plan.md", _loader.Shown!.Result.Locator);
        Assert.Equal(PreviewContent.NothingYet, _loader.Shown.Content);
        Assert.Null(_loader.Shown.Picture);
    }

    [Fact]
    public void A_read_or_picture_for_a_result_no_longer_shown_is_skipped_before_it_starts()
    {
        _loader.Show(File(@"C:\me\photo.png"));
        _loader.Show(File(@"C:\me\other.png"));
        _loader.Show(File(@"C:\me\plan.md"));
        _work.RunAll();

        Assert.Equal([@"C:\me\plan.md"], _readPaths);
        Assert.Empty(_picturePaths);
    }

    [Fact]
    public void The_same_result_shown_again_keeps_what_was_loaded()
    {
        var photo = File(@"C:\me\photo.png");
        _loader.Show(photo);
        _work.RunAll();
        var changes = _changes;

        _loader.Show(photo with { Tier = Tier.NamePrefix });

        Assert.Equal(PreviewContent.Picture, _loader.Shown!.Content);
        Assert.Equal(changes, _changes);
        Assert.Single(_readPaths);
    }

    [Fact]
    public void A_folder_shows_its_icon_with_its_details()
    {
        _loader.Show(Folder(@"C:\me\Trip"));
        _work.RunAll();

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        Assert.Null(_loader.Shown.Details!.Preview.Size);
    }

    [Fact]
    public void A_file_that_cannot_be_read_shows_its_icon_and_no_details()
    {
        _loader.Show(File(@"C:\me\gone.txt"));
        _work.RunAll();

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        Assert.Null(_loader.Shown.Details);
    }

    [Fact]
    public void An_app_shows_its_icon_at_once_as_an_application_without_reading_the_disk()
    {
        _loader.Show(new Result("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", Kind.App, Tier.ExactName));

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        Assert.Same(PreviewText.AppRead, _loader.Shown.Details);
        _work.RunAll();
        Assert.Empty(_readPaths);
    }

    [Theory]
    [InlineData(Kind.Command)]
    [InlineData(Kind.Settings)]
    [InlineData(Kind.Answer)]
    [InlineData(Kind.Clipboard)]
    [InlineData(Kind.WebSearch)]
    [InlineData(Kind.Suggestion)]
    public void Any_other_result_shows_its_icon_at_once_and_nothing_is_read(Kind kind)
    {
        _loader.Show(new Result("x", @"C:\me\photo.png", kind, Tier.None));

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        Assert.Null(_loader.Shown.Details);
        _work.RunAll();
        Assert.Empty(_readPaths);
    }

    /// <summary>A clipboard entry of <paramref name="type"/> holding <paramref name="copied"/> (ADR 0016).</summary>
    private Result Entry(EntryType type, Copied copied, uint colour = 0)
    {
        _copies[7] = copied;
        return new Result("its name", "", Kind.Clipboard, Tier.None,
            Entry: new ClipboardEntry(7, Modified, "Notepad", copied.Content, false) { Type = type, Colour = colour });
    }

    [Fact]
    public void A_copied_text_is_shown_whole_and_said_to_be_what_it_is()
    {
        var text = string.Concat(Enumerable.Repeat("one line of it\r\n", 5_000)) + "the end";
        _loader.Show(Entry(EntryType.Text, new Copied(ContentKind.Text) { Text = text }));

        Assert.Equal(PreviewContent.NothingYet, _loader.Shown!.Content);
        _work.RunAll();
        Assert.Equal(PreviewContent.Text, _loader.Shown.Content);
        Assert.Equal(text, _loader.Shown.Text);
        Assert.False(_loader.Shown.IsFixedWidth);
        Assert.StartsWith("Text · ", _loader.Shown.Heading);
        Assert.Empty(_readPaths);
    }

    [Fact]
    public void Code_has_its_parts_copied_or_in_a_file_and_other_text_has_none()
    {
        const string Text = "var a = 12;";
        CodePart[] parts = [new(CodeKind.Keyword, 0, 3), new(CodeKind.Number, 8, 2)];
        _files[@"C:\me\a.cs"] = new Preview(PreviewShows.Text, Text, 11, Modified);
        _files[@"C:\me\a.txt"] = new Preview(PreviewShows.Text, Text, 11, Modified);

        IReadOnlyList<CodePart> Code(Result result)
        {
            _loader.Show(result);
            _work.RunAll();
            Assert.Equal((PreviewContent.Text, Text), (_loader.Shown!.Content, _loader.Shown.Text));
            return _loader.Shown.Code ?? [];
        }
        Assert.Equal(parts, Code(File(@"C:\me\a.cs")));
        Assert.Empty(Code(File(@"C:\me\a.txt")));
        Assert.Equal(parts, Code(Entry(EntryType.Code, new Copied(ContentKind.Text) { Text = Text })));
        _loader.Show(null);
        Assert.Empty(Code(Entry(EntryType.Text, new Copied(ContentKind.Text) { Text = Text })));
    }

    [Fact]
    public void A_colour_is_shown_at_once_with_nothing_read()
    {
        _loader.Show(Entry(EntryType.Colour, new Copied(ContentKind.Text) { Text = "#F5A524" }, 0xF5A524FF));

        Assert.Equal(PreviewContent.Colour, _loader.Shown!.Content);
        Assert.Equal("Color", _loader.Shown.Heading);
    }

    [Fact]
    public void A_copied_image_shows_its_small_picture_until_the_large_one_is_made()
    {
        _loader.PicturePixels = (616, 528);
        _loader.Show(Entry(EntryType.Image, new Copied(ContentKind.Image) { Image = new byte[2048], ImageWidth = 1200, ImageHeight = 800 }));

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
        _work.RunAll();
        Assert.Equal(PreviewContent.Picture, _loader.Shown.Content);
        Assert.Equal(Photo, _loader.Shown.Picture);
        Assert.Equal((616, 528), _imagePixels);
        Assert.StartsWith("Image · 1200 × 800 · 2", _loader.Shown.Heading);
    }

    [Fact]
    public void One_copied_file_is_previewed_as_in_a_search()
    {
        _loader.Show(Entry(EntryType.Image, new Copied(ContentKind.Files) { Paths = [@"C:\me\photo.png"] }));
        _work.RunAll();

        Assert.Equal(PreviewContent.Picture, _loader.Shown!.Content);
        Assert.Equal("photo.png", _loader.Shown.Heading);
        Assert.Equal(1536UL, _loader.Shown.Details!.Preview.Size);
        Assert.Equal(@"C:\me\photo.png", _loader.Shown.File!.Locator);
        Assert.Null(_imagePixels);
    }

    [Fact]
    public void Several_copied_files_are_listed_by_name_and_not_read()
    {
        _loader.Show(Entry(EntryType.File, new Copied(ContentKind.Files) { Paths = [@"C:\me\Notes.md", @"C:\me\Trip\"] }));
        _work.RunAll();

        Assert.Equal(PreviewContent.Text, _loader.Shown!.Content);
        Assert.Equal("Notes.md\nTrip", _loader.Shown.Text);
        Assert.Equal("2 items", _loader.Shown.Heading);
        Assert.Empty(_readPaths);
    }

    [Fact]
    public void An_entry_that_is_gone_shows_its_icon()
    {
        var gone = Entry(EntryType.Text, new Copied(ContentKind.Text) { Text = "x" });
        _copies.Clear();
        _loader.Show(gone);
        _work.RunAll();

        Assert.Equal(PreviewContent.Icon, _loader.Shown!.Content);
    }

    [Fact]
    public void Hidden_it_forgets_everything_and_what_arrives_later_is_dropped()
    {
        _loader.Show(File(@"C:\me\photo.png"));
        _work.RunReads();

        _loader.Show(null);
        _work.RunAll();

        Assert.Null(_loader.Shown);
        Assert.Empty(_picturePaths);
    }

    [Fact]
    public void Each_change_is_announced_once()
    {
        _loader.Show(File(@"C:\me\photo.png"));
        Assert.Equal(1, _changes);
        _work.RunReads();
        _work.RunInterface();
        // Read: the details arrive, the picture's place still empty.
        Assert.Equal(2, _changes);
        _work.RunPictures();
        _work.RunInterface();
        Assert.Equal(3, _changes);
        _loader.Show(null);
        _loader.Show(null);
        Assert.Equal(4, _changes);
    }

    /// <summary>The loader's threads and clock, run by hand.</summary>
    private sealed class ManualWork : IPreviewWork
    {
        private readonly Queue<Action> _reads = [], _copies = [], _pictures = [], _interface = [];
        private readonly List<(TimeSpan At, Action Act, Timer Timer)> _timers = [];
        private TimeSpan _now;

        public void Read(Action work) => _reads.Enqueue(work);

        public void ReadCopy(Action work) => _copies.Enqueue(work);

        public void MakePicture(Action work) => _pictures.Enqueue(work);

        public void OnInterface(Action act) => _interface.Enqueue(act);

        public IDisposable After(TimeSpan delay, Action act)
        {
            var timer = new Timer();
            _timers.Add((_now + delay, act, timer));
            return timer;
        }

        public void RunReads() => Drain(_reads);

        public void RunPictures() => Drain(_pictures);

        public void RunInterface() => Drain(_interface);

        public void RunAll()
        {
            while (_reads.Count + _copies.Count + _pictures.Count + _interface.Count > 0)
            {
                Drain(_copies);
                RunInterface();
                RunReads();
                RunInterface();
                RunPictures();
                RunInterface();
            }
        }

        public void Advance(TimeSpan time)
        {
            _now += time;
            foreach (var (at, act, timer) in _timers.Where(t => t.At <= _now).ToArray())
            {
                _timers.RemoveAll(t => t.Timer == timer);
                if (!timer.Stopped)
                {
                    act();
                }
            }
        }

        private static void Drain(Queue<Action> queue)
        {
            while (queue.TryDequeue(out var work))
            {
                work();
            }
        }

        private sealed class Timer : IDisposable
        {
            public bool Stopped { get; private set; }

            public void Dispose() => Stopped = true;
        }
    }
}
