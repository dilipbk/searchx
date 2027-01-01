using System.Diagnostics;
using System.Runtime.InteropServices.WindowsRuntime;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.UI.ViewManagement;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// The Preview's pictures (ADR 0012, #174), the same states as on the Mac, over
/// a core of their own holding the sample apps, the Commands and a folder of a
/// few files that hold something; and, first, what #174 asks to be checked
/// before the Preview is relied on: how fast Windows makes pictures, and whether
/// other apps' picture makers run inside Ferrolight's process.
/// </summary>
internal static partial class Snapshots
{
    /// <summary>The text the Preview shows: prose on long lines, a list and a table, as on the Mac.</summary>
    private static readonly string SamplePlan = string.Join("\r\n",
        "# Trip plan",
        "",
        "Two weeks in the hills, first by bus and then on foot. Book the guest house in Bandipur early, as it fills up before the festival.",
        "",
        "## Packing",
        "",
        "- Rain jacket",
        "- Headlamp and spare batteries",
        "- नक्सा (map)",
        "",
        "| Day | Where    | Km |",
        "| --- | -------- | -- |",
        "| 1   | Bandipur |  0 |",
        "| 2   | Ramkot   | 11 |",
        "| 3   | Bandipur | 11 |",
        "| 4   | Dumre    |  9 |",
        "",
        "## Money",
        "",
        "Cash for the first three days, since the nearest machine is in Dumre.",
        "") + string.Concat(Enumerable.Repeat("More notes below what fits.\r\n", 40));

    /// <summary>The code the Preview shows in its colours, one of each part it draws, as on the Mac.</summary>
    private static readonly string SampleCode = string.Join("\r\n",
        "\"\"\"Draws the days of a trip on a map.\"\"\"",
        "import csv",
        "",
        "# Kilometres walked in an hour, uphill.",
        "PACE = 3.5",
        "",
        "def hours(days, rest=2):",
        "    total = 0",
        "    for day in days:",
        "        if day[\"km\"] is None:",
        "            continue  # a day by bus",
        "        total += int(day[\"km\"]) / PACE + rest",
        "    return round(total, 1)",
        "",
        "with open('plan.csv') as file:",
        "    print(\"Hours:\", hours(csv.DictReader(file)))",
        "") + string.Concat(Enumerable.Repeat("# More notes below what fits.\r\n", 40));

    /// <summary>What the Preview is drawn showing in a state: whether it has a place, and what fills it; null for nothing.</summary>
    private readonly record struct PreviewExpect(bool HasPlace, PreviewContent? Shows);

    /// <summary>Each state of the Preview, named for its file, as on the Mac.</summary>
    private static readonly (string Name, Action<SearchModel> Apply, PreviewExpect Expect)[] PreviewStates =
    [
        ("preview-picture", model => Pick(model, "trip", "Trip photo.png"), new(true, PreviewContent.Picture)),
        ("preview-text", model => Pick(model, "trip", "Trip plan.md"), new(true, PreviewContent.Text)),
        ("preview-code", model => Pick(model, "trip", "Trip map.py"), new(true, PreviewContent.Text)),
        ("preview-folder", model => Pick(model, "trip", "Trip"), new(true, PreviewContent.Icon)),
        // A file not downloaded from a cloud folder: its icon, as only a cloud folder can make one, the read stands in for it.
        ("preview-not-downloaded", model => Pick(model, "trip", "Trip video.mp4"), new(true, PreviewContent.Icon)),
        ("preview-command", model => model.Edit("restart"), new(true, PreviewContent.Icon)),
        // A Quicklink: the whole address it opens, on as many lines as it takes, and never the page (ADR 0019).
        ("preview-quicklink", model => model.Edit("maps coffee near Durbar Marg, Kathmandu"), new(true, PreviewContent.Icon)),
        // A Snippet: its whole text, the date filled in and the clipboard's place as written (ADR 0021).
        ("preview-snippet", model => model.Edit("mr"), new(true, PreviewContent.Text)),
        // The list Ctrl+K opens beside it, "Hide Preview" selected; and Open with's.
        ("preview-actions", model => { Pick(model, "trip", "Trip photo.png"); model.ToggleActions(); for (var i = 0; i < 5; i++) model.SelectNext(); }, new(true, PreviewContent.Picture)),
        ("preview-open-with", model => { Pick(model, "trip", "Trip plan.md"); model.Perform(ResultAction.OpenWith); }, new(true, PreviewContent.Text)),
        ("preview-correction", model => model.Edit("calcualtor"), new(true, PreviewContent.Icon)),
        // What was opened before, none of it selected: the Preview keeps its place, with a Tip in it (ADR 0013).
        ("preview-nothing-typed", model => model.Edit(""), new(true, null)),
        // The answer drawn in the field, selected, with no row: only the wider field.
        ("preview-answer-in-field", model => model.Edit("120 + 15%"), new(false, null)),
        // Scoped to apps, as on the Mac, so no "Search the web" row is offered and nothing is listed.
        ("preview-no-matches", model => model.Edit("/app zqxw"), new(false, null)),
    ];

    /// <summary>The text copied in the pictures: more than the Preview has room for.</summary>
    private static readonly string CopiedNote = string.Join("\r\n",
        "Notes for Thursday: the launch moves to the 14th so the release notes can be read by everyone first.",
        "",
        "What is left:",
        "• Record the two short clips for the website",
        "• Ask Ana to check the Spanish translation",
        "• Confirm the room for the demo, and that the projector takes USB-C",
        "",
        "Budget stays as agreed in October. If the venue asks for a deposit before Monday, send it to me and I will pay it the same day.",
        "",
        "After the launch we take a week with no new work, only answers to what people write in. The list of what comes next is in the shared folder; add to it, and we choose from it together on the 28th.",
        "",
        "For the demo itself: open with the search, then the clipboard, then the answers. Keep each under a minute and leave the last five for questions.",
        "",
        "Ana has the guest list. Two people cannot come and would like the recording, so please check that it is running before we start, and send it round the same evening.");

    /// <summary>What was copied, each thing the Preview shows its own way (ADR 0016), as on the Mac.</summary>
    private static readonly (string Name, Action<SearchModel> Apply, PreviewExpect Expect)[] CopiedPreviewStates =
    [
        ("preview-copied-text", model => PickCopy(model, "Notes for Thursday"), new(true, PreviewContent.Text)),
        ("preview-copied-link", model => PickCopy(model, "https://"), new(true, PreviewContent.Text)),
        ("preview-copied-code", model => PickCopy(model, "var total"), new(true, PreviewContent.Text)),
        ("preview-copied-color", model => PickCopy(model, "#F5A524"), new(true, PreviewContent.Colour)),
        ("preview-copied-color-actions", model => { PickCopy(model, "#F5A524"); model.ToggleActions(); model.SelectNext(); model.SelectNext(); }, new(true, PreviewContent.Colour)),
        ("preview-copied-image", model => PickCopy(model, "Image"), new(true, PreviewContent.Picture)),
        ("preview-copied-file", model => PickCopy(model, "Trip photo.png"), new(true, PreviewContent.Picture)),
        ("preview-copied-file-gone", model => PickCopy(model, "Invoice 2304.pdf"), new(true, PreviewContent.Icon)),
        ("preview-copied-files", model => PickCopy(model, "Notes.md"), new(true, PreviewContent.Text)),
    ];

    private static void PickCopy(SearchModel model, string start)
    {
        model.ShowClipboardHistory();
        var index = model.Results.ToList().FindIndex(result => result.Name.StartsWith(start, StringComparison.Ordinal));
        if (index >= 0)
        {
            model.Select(index);
        }
    }

    /// <summary>Records what <see cref="CopiedPreviewStates"/> pictures, a minute apart, over a text too long to read at once; false if one was not recorded.</summary>
    private static bool RecordCopiesToPreview(CoreLibrary core, string photo, DateTimeOffset now)
    {
        var copies = new[]
        {
            new Copied(ContentKind.Text) { Text = string.Concat(Enumerable.Repeat("A line of a very long text, about as wide as the Preview is.\r\n", 14_000)), SourceAppName = "Notepad" },
            new Copied(ContentKind.Text) { Text = string.Concat(Enumerable.Repeat("let each = items.map(\"price\", 12); // of each\r\n", 18_000)), SourceAppName = "Visual Studio Code" },
            new Copied(ContentKind.Files) { Paths = new[] { @"C:\a\Notes.md", @"C:\a\Trip.mp4", @"C:\a\Receipts" }, SourceAppName = "File Explorer" },
            new Copied(ContentKind.Files) { Paths = new[] { @"C:\a\Invoice 2304.pdf" }, SourceAppName = "File Explorer" },
            new Copied(ContentKind.Files) { Paths = new[] { photo }, SourceAppName = "File Explorer" },
            new Copied(ContentKind.Text) { Text = "var total = items\r\n    .Select(item => item.Price)\r\n    .Sum();\r\n\r\n// Nothing is sent below ten.\r\nif (total < 10) return null;\r\nConsole.WriteLine($\"Total: {total}\");\r\n\r\n/* What each one is called,\r\n   and its colour. */\r\nforeach (var item in items)\r\n{\r\n    Show(item.Name, 0xF5A524);\r\n}", SourceAppName = "Visual Studio Code" },
            new Copied(ContentKind.Text) { Text = "https://example.com/images/header.jpg", SourceAppName = "Microsoft Edge" },
            new Copied(ContentKind.Image) { Image = File.ReadAllBytes(photo), ImageFormat = ImageFormat.Png, ImageWidth = 1200, ImageHeight = 800, SourceAppName = "Snipping Tool" },
            new Copied(ContentKind.Text) { Text = "#F5A524", SourceAppName = "Figma" },
            new Copied(ContentKind.Text) { Text = CopiedNote, SourceAppName = "Notepad" },
        };
        return copies.Index().All(copy =>
            core.RecordClipboard(copy.Item with { CopiedAt = now.AddMinutes(copy.Index - copies.Length) }, out _) == RecordClipboardOutcome.Added);
    }

    /// <summary>Scrolls the copied text to its end, as Alt+Down does, picturing it there, and times drawing the costliest things to preview.</summary>
    private static async Task ScrollAndTimeCopiesAsync(PanelWindow panel, SearchModel model, string folder, string themeName, double scale,
        (int Width, int Height) panelSize, CheckReport report)
    {
        async Task ShowAsync(string start, PreviewContent content)
        {
            PickCopy(model, start);
            for (var waited = 0; waited < 50 && (panel.PreviewNow?.Content != content || panel.PreviewNow.Result != model.Selected); waited++)
            {
                await Task.Delay(100);
            }
            await Task.Delay(300);
        }
        await ShowAsync("Notes for Thursday", PreviewContent.Text);
        report.Check(!panel.PreviewReadToTheEnd, "a copied text longer than the Preview says there is more");
        for (var presses = 0; presses < 20 && !panel.PreviewReadToTheEnd; presses++)
        {
            panel.ScrollPreview(down: true);
            await Task.Delay(150);
        }
        report.Check(panel.PreviewReadToTheEnd, "scrolled to its end, it no longer says there is more");
        await SaveTipAsync(panel, folder, $"search-preview-copied-text-end-{themeName}.png", scale, panelSize, report);

        foreach (var (what, start, content) in new[]
        {
            ("a copied text of 860,000 characters", "A line of a very long", PreviewContent.Text),
            ("copied code of 860,000 characters", "let each", PreviewContent.Text),
            ("a copied image", "Image", PreviewContent.Picture),
            ("a copied colour", "#F5A524", PreviewContent.Colour),
        })
        {
            await ShowAsync(start, content);
            report.Check(panel.PreviewNow?.Content == content, $"{what} is shown in the Preview");
            var times = Enumerable.Range(0, 30).Select(_ => panel.TimePreview()).Order().ToArray();
            report.Note(string.Create(System.Globalization.CultureInfo.InvariantCulture,
                $"drawing the Preview of {what} takes {times[15]:0.00} ms at the median, {times[28]:0.00} ms at the 95th percentile"));
        }
    }

    private static void Pick(SearchModel model, string query, string name)
    {
        model.Edit(query);
        var index = model.Results.ToList().FindIndex(result => result.Name == name);
        if (index >= 0)
        {
            model.Select(index);
        }
    }

    /// <summary>A photo-sized PNG of colour bands with a sun, 1200 by 800, as a camera's picture would be.</summary>
    private static byte[]? SamplePhoto()
    {
        const int Width = 1200, Height = 800;
        var bgra = new byte[Width * Height * 4];
        for (var y = 0; y < Height; y++)
        {
            for (var x = 0; x < Width; x++)
            {
                var at = (y * Width + x) * 4;
                var sun = (x - 860) * (x - 860) + (y - 220) * (y - 220) < 110 * 110;
                var ground = y > 560 + (int)(40 * Math.Sin(x / 90.0));
                (byte b, byte g, byte r) = sun ? ((byte)0x40, (byte)0xC8, (byte)0xF8)
                    : ground ? ((byte)0x30, (byte)(0x70 + y / 20), (byte)0x40)
                    : ((byte)(0xF0 - y / 6), (byte)(0xB0 - y / 8), (byte)0x70);
                bgra[at] = b;
                bgra[at + 1] = g;
                bgra[at + 2] = r;
                bgra[at + 3] = 0xFF;
            }
        }
        return ImageCodec.EncodePng(new DecodedImage(Width, Height, bgra));
    }

    /// <summary>Runs <paramref name="work"/> on a thread of its own in a single-threaded apartment, as the Preview's pictures are made.</summary>
    private static Task<T> OnSta<T>(Func<T> work)
    {
        var done = new TaskCompletionSource<T>(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() =>
        {
            try
            {
                done.SetResult(work());
            }
            catch (Exception exception)
            {
                done.SetException(exception);
            }
        })
        { IsBackground = true, Name = "Ferrolight snapshot pictures" };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return done.Task;
    }

    private static HashSet<string> LoadedModules()
    {
        using var process = Process.GetCurrentProcess();
        return process.Modules.Cast<ProcessModule>().Select(module => module.ModuleName ?? "").ToHashSet(StringComparer.OrdinalIgnoreCase);
    }

    private static HashSet<int> Surrogates() =>
        Process.GetProcessesByName("dllhost").Select(process => process.Id).ToHashSet();

    /// <summary>
    /// What #174 asks to be checked first: how long Windows takes to make the
    /// pictures of the sample photo and of images and sounds Windows ships, and
    /// which picture makers run inside Ferrolight's process, by the modules it
    /// loads while making them, or in a COM surrogate (dllhost) of their own.
    /// </summary>
    private static async Task CheckPicturesAsync(string photo, CheckReport report)
    {
        var (width, height) = PanelLayout.PicturePixels(1.0);
        var files = new List<string> { photo };
        foreach (var pattern in new[] { (@"Web\Wallpaper\Windows", "*.jpg"), (@"Web\Screen", "*.jpg"), (@"Web\Screen", "*.png"), ("Media", "*.wav") })
        {
            var where = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), pattern.Item1);
            if (Directory.Exists(where) && Directory.EnumerateFiles(where, pattern.Item2).FirstOrDefault() is string found)
            {
                files.Add(found);
            }
        }
        var modulesBefore = LoadedModules();
        var surrogatesBefore = Surrogates();
        foreach (var file in files)
        {
            // Made twice: the first time, as when a file is first selected; the second from Windows' cache of pictures.
            var timer = Stopwatch.StartNew();
            var first = await OnSta(() => PreviewPictures.Make(file, width, height));
            var firstTime = timer.ElapsedMilliseconds;
            timer.Restart();
            await OnSta(() => PreviewPictures.Make(file, width, height));
            var again = timer.ElapsedMilliseconds;
            var made = first is BgraImage picture ? $"{picture.Width}×{picture.Height}" : "no picture";
            report.Note($"preview picture of {Path.GetFileName(file)}: {made} in {firstTime} ms, then {again} ms from Windows' cache");
            report.Check(firstTime < PreviewLoader.GiveUpAfter.TotalMilliseconds,
                $"Windows made the Preview's picture of {Path.GetFileName(file)} within the two seconds it is waited for ({firstTime} ms)");
        }
        report.Check(await OnSta(() => PreviewPictures.Make(photo, width, height)) is not null, "Windows made a picture of the sample photo");
        var newModules = LoadedModules().Except(modulesBefore).Order().ToArray();
        var newSurrogates = Surrogates().Except(surrogatesBefore).Count();
        report.Note($"preview pictures: modules loaded into Ferrolight's process while making them: {(newModules.Length > 0 ? string.Join(", ", newModules) : "none")}; "
            + $"COM surrogate (dllhost) processes started meanwhile: {newSurrogates}");
    }

    /// <summary>The Tips pictured, each the first the panel shows on opening: Flick holding up a sign, asleep, and beaming.</summary>
    private static readonly (string Name, TipSign Sign, string[] Parts)[] TipStates =
    [
        ("preview-tip-slash", TipSign.Slash, ["armRightRaised", "pupils", "signCard", "slash"]),
        ("preview-tip-keyword", TipSign.Keyword, ["armRightRaised", "pupils", "signCard", "keywordText", "keywordSpace"]),
        ("preview-tip-hotkey", TipSign.Hotkey, ["armRightRaised", "pupils", "signCard", "hotkeyHeld", "hotkeyKey", "hotkeyText"]),
        ("preview-tip-snippet", TipSign.Snippet, ["armRightRaised", "pupils", "signCard", "snippetLines", "snippetCursor"]),
        ("preview-tip-window", TipSign.Window, ["armRightRaised", "pupils", "signCard", "windowFrame", "windowBar"]),
        ("preview-tip-commands", TipSign.None, ["armRightRest", "sleepEyes", "zLarge", "zSmall"]),
        ("preview-tip-star", TipSign.Star, ["armRightRaised", "beamEyes", "signCard", "star"]),
    ];

    /// <summary>Hides the panel and shows it again with nothing typed until it opens on the Tip with <paramref name="sign"/>, the core giving the next each time.</summary>
    private static async Task<bool> OpenOnTipAsync(PanelWindow panel, SearchModel model, PixelRect workArea, double scale, TipSign sign)
    {
        for (var opening = 0; opening < 16; opening++)
        {
            panel.HidePanel();
            panel.ShowAt(workArea, scale);
            model.Edit("");
            await Task.Delay(100);
            if (panel.TipNow?.Sign == sign)
            {
                return true;
            }
        }
        return false;
    }

    private static async Task SaveTipAsync(PanelWindow panel, string folder, string file, double scale, (int Width, int Height) panelSize, CheckReport report)
    {
        var bitmap = new RenderTargetBitmap();
        await bitmap.RenderAsync(panel.Contents);
        var image = new BgraImage((await bitmap.GetPixelsAsync()).ToArray(), bitmap.PixelWidth, bitmap.PixelHeight);
        await CheckAndSaveAsync(folder, file, image, scale, panelSize, report);
    }

    /// <summary>
    /// The Tip in the Preview (ADR 0013, #197): three Tips with Windows' animations
    /// on, whatever the runner has, then the 7-second change, then one with them
    /// off, when Flick is still and the Tip stays until the panel opens again. In a
    /// contrast theme each is the words alone. Narrator reads "Tip:", the title and
    /// the text; hidden, the Tip goes and nothing moves.
    /// </summary>
    private static async Task PictureTipsAsync(PanelWindow panel, SearchModel model, string folder, string themeName,
        PixelRect workArea, double scale, (int Width, int Height) panelSize, CheckReport report)
    {
        var contrast = new AccessibilitySettings().HighContrast;
        try
        {
            panel.AnimationsForced = true;
            foreach (var (name, sign, parts) in TipStates)
            {
                var opened = await OpenOnTipAsync(panel, model, workArea, scale, sign);
                await Task.Delay(400);
                await SaveTipAsync(panel, folder, $"search-{name}-{themeName}.png", scale, panelSize, report);
                var tip = panel.TipNow;
                report.Check(opened && tip?.Sign == sign && panel.PreviewNow is null,
                    $"search-{name}: the panel opened with nothing selected shows the {sign} Tip (\"{tip?.Title}\": \"{tip?.Text}\")");
                report.Check(tip is not null && panel.PreviewSpoken == TipPicture.Spoken(tip),
                    $"search-{name}: Narrator reads one element, \"{panel.PreviewSpoken}\"");
                if (contrast)
                {
                    report.Check(!panel.FlickShown && !panel.FlickMoves, $"search-{name}: in a contrast theme the Tip is text alone, with no Flick and no glow");
                }
                else
                {
                    var drawn = panel.FlickParts;
                    report.Check(panel.FlickShown && panel.FlickMoves && parts.All(drawn.Contains),
                        $"search-{name}: Flick is drawn in its glow and moves, with {string.Join(", ", parts)} (drawn: {string.Join(", ", drawn)})");
                }
            }

            // Left showing, the next Tip comes after 7 seconds.
            var first = panel.TipNow;
            await Task.Delay(TipRotation.Period + TimeSpan.FromSeconds(1));
            var second = panel.TipNow;
            report.Check(first is not null && second is not null && second != first,
                $"after 7 seconds the next Tip shows (\"{first?.Title}\", then \"{second?.Title}\")");
            if (!contrast)
            {
                // Flick lowered the old sign and raised the new one: one right arm is left, and the new words show.
                var arms = panel.FlickParts.Count(part => part.StartsWith("armRight", StringComparison.Ordinal));
                report.Check(arms == 1 && panel.FlickMoves && panel.TipTitleShown == second?.Title,
                    $"after the change Flick holds one sign, the old arm gone, and the words read \"{panel.TipTitleShown}\" (drawn: {string.Join(", ", panel.FlickParts)})");
            }

            // Windows' animations off: Flick still, and the Tip stays until the panel opens again, with no fade.
            panel.AnimationsForced = false;
            var stillOpened = await OpenOnTipAsync(panel, model, workArea, scale, TipSign.Slash);
            var still = panel.TipNow;
            await Task.Delay(400);
            await SaveTipAsync(panel, folder, $"search-preview-tip-still-{themeName}.png", scale, panelSize, report);
            report.Check(stillOpened && still is not null && !panel.FlickMoves && panel.FlickShown == !contrast,
                $"search-preview-tip-still: with Windows' animations off, {(contrast ? "the words alone" : "Flick is drawn still")} (\"{still?.Title}\")");
            await Task.Delay(TipRotation.Period + TimeSpan.FromSeconds(1));
            report.Check(still is not null && panel.TipNow == still, $"with animations off the Tip stays while the panel shows (\"{panel.TipNow?.Title}\")");

            // A Result selected: its Preview replaces the Tip at once.
            model.SelectNext();
            report.Check(panel.TipNow is null && model.Selected is not null, $"selecting {model.Selected?.Name} takes the Tip away at once");
            model.SelectPrevious();

            panel.HidePanel();
            report.Check(panel.TipNow is null && !panel.FlickMoves, "hidden, the panel shows no Tip and nothing moves");
        }
        catch (Exception exception)
        {
            report.Fail($"the Tip's pictures stopped: {exception}");
        }
        finally
        {
            panel.AnimationsForced = null;
            panel.ShowAt(workArea, scale);
        }
    }

    /// <summary>The Preview's states, each rendered to a picture and checked, in the run's theme.</summary>
    private static async Task PicturePreviewAsync(string folder, string themeName, PixelRect workArea, double scale,
        (int Width, int Height) panelSize, CheckReport report)
    {
        var home = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Temp", $"Ferrolight preview {themeName} {Environment.ProcessId}");
        // Beside the sample folder, so it is not indexed: a core keeps Snippets only in a data folder.
        var data = home + " data";
        Remove(home);
        Remove(data);
        try
        {
            Directory.CreateDirectory(Path.Combine(home, "Trip"));
            var photo = Path.Combine(home, "Trip photo.png");
            File.WriteAllBytes(photo, await OnSta(SamplePhoto) ?? []);
            File.WriteAllText(Path.Combine(home, "Trip plan.md"), SamplePlan);
            File.WriteAllBytes(Path.Combine(home, "Trip video.mp4"), []);
            File.WriteAllText(Path.Combine(home, "Trip map.py"), SampleCode);
            var threeDaysAgo = DateTime.Now.AddDays(-3);
            foreach (var name in new[] { "Trip photo.png", "Trip plan.md", "Trip video.mp4", "Trip map.py" })
            {
                File.SetLastWriteTime(Path.Combine(home, name), threeDaysAgo);
            }
            Directory.SetLastWriteTime(Path.Combine(home, "Trip"), threeDaysAgo);

            await CheckPicturesAsync(photo, report);

            using var core = new CoreLibrary();
            report.Check(core.SetDataDirectory(data) && AddSnippets(core), "the Preview's core took the sample Snippets");
            core.ReplaceItems(Kind.App, SampleApps);
            core.ReplaceItems(Kind.Settings, SettingsPages.Items);
            core.ReplaceItems(Kind.Command, SystemCommands.Items);
            core.IndexFolders(home, "");
            report.Check(await IndexedAsync(core), $"the Preview's sample folder was indexed ({core.IndexStatus().Files} files)");
            // Two of its files opened with nothing typed, so they are listed with nothing typed.
            foreach (var name in new[] { "Trip plan.md", "Trip photo.png" })
            {
                if (core.Search(name, 50).FirstOrDefault(result => result.Name == name) is { } item)
                {
                    core.RecordPick("", item);
                }
            }
            core.ShowsPreview = true;
            var actions = new SystemActions
            {
                AppsToOpen = _ => SampleOpenWithApps,
                AppFor = aumid => SampleEntries.FirstOrDefault(entry => entry.Aumid == aumid),
            };
            var model = new SearchModel(core, _ => { }, () => { }, _ => true, actions: actions);
            report.Check(model.ShowsPreview, "the Preview's pictures' model has the Preview on, as the core keeps it");
            var panel = new PanelWindow(model) { HidesWhenDeactivated = false, UserFolder = KnownFolders.Profile };
            var real = panel.ReadForPreview;
            panel.ReadForPreview = result => result.Locator.EndsWith(".mp4", StringComparison.OrdinalIgnoreCase)
                ? new PreviewRead(new Preview(PreviewShows.Icon, "", 184_300_000, real(result).Preview.Modified), PreviewPictures.TypeName(result.Locator, false))
                : real(result);
            panel.UseSolidBackground();
            panel.ShowAt(workArea, scale);
            try
            {
                var wide = Math.Min((int)Math.Round((PanelLayout.Width + PanelLayout.PreviewWidth) * scale), workArea.Width);
                async Task PictureStatesAsync((string, Action<SearchModel>, PreviewExpect)[] states)
                {
                foreach (var (name, apply, expect) in states)
                {
                    apply(model);
                    // Until what the state shows is loaded: a file's details, then its picture or text.
                    var loaded = false;
                    for (var waited = 0; waited < 100 && !loaded; waited++)
                    {
                        await Task.Delay(100);
                        var shown = panel.PreviewNow;
                        var isFile = shown is { File: not null } or { Result.Kind: Kind.File or Kind.Folder };
                        var hasDetails = shown is null || ((!isFile || shown.Details is not null) && (shown.Result.Entry is null || shown.Heading.Length > 0));
                        loaded = panel.PreviewPlace.HasPlace == expect.HasPlace && shown?.Content == expect.Shows && hasDetails;
                    }
                    await Task.Delay(300);
                    var bitmap = new RenderTargetBitmap();
                    await bitmap.RenderAsync(panel.Contents);
                    var image = new BgraImage((await bitmap.GetPixelsAsync()).ToArray(), bitmap.PixelWidth, bitmap.PixelHeight);
                    await CheckAndSaveAsync(folder, $"search-{name}-{themeName}.png", image, scale, panelSize, report);
                    var now = panel.PreviewNow;
                    report.Check(loaded, $"search-{name}: the Preview {(expect.HasPlace ? $"shows {expect.Shows?.ToString().ToLowerInvariant() ?? "nothing"}" : "has no place")} (it {(panel.PreviewPlace.HasPlace ? $"shows {now?.Content.ToString().ToLowerInvariant() ?? "nothing"}" : "has no place")})");
                    var placement = panel.Placement;
                    report.Check(placement.Width == wide, $"search-{name}: the panel is 1,020 wide with the Preview on ({placement.Width} pixels, {wide} expected)");
                    var tall = (int)Math.Round(PanelLayout.Height(expect.HasPlace ? PanelLayout.VisibleRows : 0, panel.TextScale) * scale);
                    if (name != "preview-correction")
                    {
                        report.Check(placement.Height == tall, $"search-{name}: the panel is {(expect.HasPlace ? "as tall as eight rows" : "the field alone")} ({placement.Height} pixels, {tall} expected)");
                    }
                    if (expect.HasPlace)
                    {
                        report.Check(Math.Abs(panel.PreviewPlace.Width - PanelLayout.PreviewWidth) < 1, $"search-{name}: the Preview is 340 wide ({panel.PreviewPlace.Width:0.#})");
                    }
                    if (now is not null)
                    {
                        var spoken = panel.PreviewSpoken;
                        report.Check(spoken.StartsWith($"Preview of {PreviewText.Name(now.Result)}", StringComparison.Ordinal),
                            $"search-{name}: Narrator reads one element, \"{spoken}\"");
                        report.Note($"search-{name}: the Preview draws {now.Content.ToString().ToLowerInvariant()}{(now.Picture is BgraImage made ? $" ({made.Width}×{made.Height})" : "")}, under it \"{string.Join("\" / \"", panel.PreviewWordsShown)}\"");
                    }
                    if (name == "preview-picture")
                    {
                        report.Check(panel.PreviewWordsShown.Any(line => line.Contains("1200 × 800", StringComparison.Ordinal)), $"search-{name}: under the image is its size in pixels");
                    }
                    if (name == "preview-quicklink")
                    {
                        report.Check(now is not null && panel.PreviewWordsShown.Contains(now.Result.Locator) && now.Result.Locator.EndsWith("Kathmandu", StringComparison.Ordinal) && panel.PreviewAddressIsWhole,
                            $"search-{name}: under its name is the whole address");
                    }
                    if (name == "preview-snippet")
                    {
                        report.Check(now?.Text is { } text && text.Contains("> {clipboard}", StringComparison.Ordinal) && !text.Contains("{date}", StringComparison.Ordinal),
                            $"search-{name}: the date is filled in, and the clipboard's place is as written");
                    }
                    if (name is "preview-text" or "preview-copied-text")
                    {
                        report.Check(panel.PreviewWordsShown.Contains(PreviewText.ScrollHint), $"search-{name}: the text says how to scroll to the rest");
                    }
                    if (panel.TipNow is { } shownTip)
                    {
                        report.Note($"search-{name}: the Preview shows the Tip \"{shownTip.Title}\", with nothing selected");
                    }
                    if (name == "preview-nothing-typed")
                    {
                        report.Check(panel.TipNow is not null && panel.PreviewSpoken.StartsWith("Tip: ", StringComparison.Ordinal),
                            $"search-{name}: with nothing selected the Preview shows a Tip, and Narrator reads \"{panel.PreviewSpoken}\"");
                    }
                    if (model.ActionList is { } list)
                    {
                        report.Note($"search-{name}: the list beside it holds {list.Count} entries, entry {list.SelectedIndex + 1} selected"
                            + (list.IsOpenWith ? "" : $" (\"{list.Actions[list.SelectedIndex].Title(list.Result, model.ShowsPreview)}\")"));
                    }
                }
                }
                await PictureStatesAsync(PreviewStates);

                // What was copied, in a history of its own with a key of zeros (ADR 0016).
                report.Check(core.OpenClipboard(Path.Combine(home, "clipboard"), new byte[CoreLibrary.ClipboardKeyLength]) == OpenClipboardOutcome.Opened
                    && RecordCopiesToPreview(core, photo, DateTimeOffset.Now), "the copies to preview were recorded");
                panel.ReadClipboardEntry = core.ClipboardEntry;
                await PictureStatesAsync(CopiedPreviewStates);
                await ScrollAndTimeCopiesAsync(panel, model, folder, themeName, scale, panelSize, report);
                core.CloseClipboard();
                model.Edit("");

                await PictureTipsAsync(panel, model, folder, themeName, workArea, scale, panelSize, report);

                // Hidden, it forgets what it read; turned off, the panel is as narrow as before.
                model.Edit("trip");
                panel.HidePanel();
                report.Check(panel.PreviewNow is null, "hidden, the Preview forgets what it read");
                panel.ShowAt(workArea, scale);
                model.TogglePreview();
                await Task.Delay(300);
                report.Check(!core.ShowsPreview && !panel.PreviewPlace.HasPlace && panel.Placement.Width == Math.Min((int)Math.Round(PanelLayout.Width * scale), workArea.Width),
                    $"Alt+P's action hides the Preview and the panel is 680 wide again ({panel.Placement.Width} pixels)");
            }
            finally
            {
                panel.HidePanel();
            }
        }
        catch (Exception exception)
        {
            report.Fail($"the Preview's pictures stopped: {exception}");
        }
        finally
        {
            if (!Remove(home))
            {
                report.Note($"{home} could not be removed; it is left for the runner to clean up");
            }
        }
    }
}
