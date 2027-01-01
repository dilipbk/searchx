using System.Diagnostics;
using System.Globalization;
using System.Numerics;
using System.Runtime.InteropServices.WindowsRuntime;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Hosting;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using Windows.Graphics;
using Windows.Graphics.Imaging;
using Windows.System;
using Windows.UI.Text;
using Windows.UI.ViewManagement;
using WinRT;
using LogicalDirection = Microsoft.UI.Xaml.Documents.LogicalDirection;
using Run = Microsoft.UI.Xaml.Documents.Run;
using TextHighlighter = Microsoft.UI.Xaml.Documents.TextHighlighter;
using TextRange = Microsoft.UI.Xaml.Documents.TextRange;

namespace Ferrolight.App;

/// <summary>
/// The panel's window: made once and kept hidden, so it shows at once. It has
/// no taskbar button and no Alt+Tab entry, stays on top, shows on the monitor
/// the pointer is on, and hides on Esc or when clicked away. It draws what the
/// SearchModel holds and hands it every key; it decides nothing itself. An
/// Instant Answer that fits is drawn in the field after the Query, as on the
/// Mac (<see cref="InlineAnswer"/>): it is still the first Result, selected
/// first, and has no row. A Scope the core names shows as a chip before the
/// field, which holds only the words after it, and the Completion is drawn in
/// grey after the text while the caret ends it (<see cref="InlineCompletion"/>).
/// The Selected Result sits on the drop, which slides between rows and is the
/// only thing that moves (ADR 0010, <see cref="SelectionDrop"/>), and shows its
/// Key Hint at its right. With the Preview on, the panel is wider and shows
/// what the Result it is about holds at the Results' right (ADR 0012), loaded
/// off its thread by a <see cref="PreviewLoader"/>.
/// </summary>
public sealed partial class PanelWindow : Window
{
    private readonly SearchModel _model;
    private readonly UISettings _uiSettings = new();
    /// <summary>The rows, in the order of their Results: one for each Result listed, but the answer drawn in the field.</summary>
    private readonly List<RowView> _rows = [];
    private readonly Style _rowStyle, _rowContentStyle, _rowIconStyle;
    private readonly FontFamily _fixedWidthFont;
    private readonly DataTemplate _nameWithWords;
    private readonly Style _rowLeadStyle, _rowNameStyle, _rowEmphasisNameStyle, _rowAnswerStyle, _rowSubtitleStyle, _keyHintStyle, _scopeTileStyle;
    private readonly Style _inlineAnswerStyle, _inlineAnswerSelectedStyle, _previewGlyphStyle;
    private readonly Style _swatchStyle;
    private PixelRect _workArea;
    private double _scale = 1.0;
    private IReadOnlyList<Result>? _listed;
    /// <summary>Whether the first of the Results listed is drawn in the field, and so has no row.</summary>
    private bool _answerInField;
    /// <summary>Whether the answer in the field is drawn as selected.</summary>
    private bool _answerDrawnSelected;

    /// <summary>Whether the answer in the field fitted when last measured: measured again only when what decides it changes, not as the selection moves.</summary>
    private readonly Fitting _answerFitting = new();
    /// <summary>Where the answer in the field was last placed, for <see cref="AnswerPlacement"/>; null when none is drawn.</summary>
    private AnswerMeasures? _placement;

    /// <summary>Whether the Completion fitted when last measured, as for the answer: not measured again as the caret moves.</summary>
    private readonly Fitting _completionFitting = new();
    /// <summary>Where the Completion was last placed, for <see cref="CompletionPlacement"/>; null when none is drawn.</summary>
    private CompletionMeasures? _completionPlacement;

    /// <summary>The Scope shown as the chip now; null when none is.</summary>
    private ChosenScope? _shownChip;

    /// <summary>Never shown: measures how wide the Query, and the answer after it, are in the field's font.</summary>
    private readonly TextBlock _measure = new() { TextWrapping = TextWrapping.NoWrap };
    /// <summary>Never shown: measures how wide an answer's name is in its row's font, to cut it in its middle.</summary>
    private readonly TextBlock _measureName = new() { TextWrapping = TextWrapping.NoWrap };
    private static readonly global::Windows.Foundation.Size Unbounded = new(double.PositiveInfinity, double.PositiveInfinity);
    /// <summary>The parts of the field's template the answer is placed by, found once it has them.</summary>
    private ScrollViewer? _textHolder;
    private FrameworkElement? _clearButton;
    private int? _selectedRow;
    /// <summary>The row the drop rests behind, of the rows made in listing <see cref="_dropListing"/>; null for none.</summary>
    private int? _dropRow;
    private int _listing, _dropListing = -1;
    private Microsoft.UI.Composition.CompositionAnimation? _dropSlide, _dropStretch;
    /// <summary>The spring the drop last set off by, and when.</summary>
    private (DropSpring Spring, long At) _dropMoving;
    private Result? _announced;
    /// <summary>The Command asking before it runs when the rows were made, whose row says so.</summary>
    private Result? _listedConfirming;
    /// <summary>What had failed when the rows were made, which the selected row says.</summary>
    private ActionFailure? _listedFailure;
    /// <summary>What the list Ctrl+K opened that is drawn in place of the rows is about, and whether it lists Open with's apps; null while the Results are.</summary>
    private (Result Result, bool IsOpenWith)? _listedActions;
    /// <summary>The selected entry of the list Ctrl+K opened, as drawn.</summary>
    private int? _selectedEntry;
    /// <summary>What was last read out to Narrator for the list Ctrl+K opened.</summary>
    private string? _announcedEntry;
    /// <summary>The first nine rows' shortcuts, "Ctrl+1" to "Ctrl+9", shown while Ctrl alone is held.</summary>
    private readonly List<TextBlock> _shortcutLabels = [];
    /// <summary>Whether the rows' shortcuts are drawn.</summary>
    private bool _shortcutsShown;
    /// <summary>How many deletes the panel last offered to undo, and what ends the offer; see <see cref="OfferUndo"/>.</summary>
    private int _undosOffered;
    private IDisposable? _undoOffer;
    /// <summary>Whether the press of Ctrl+Z held down undid a delete.</summary>
    private bool _undidDelete;
    private DateTimeOffset? _hiddenByClickingAwayAt;
    private bool _composing;
    private int _keysPressed;
    private int _charactersReceived;
    /// <summary>Keeps the field and the model in step: typing the model has not seen is kept, and what the core makes of it written back.</summary>
    private readonly FieldSync _field;
    private Icons? _icons;

    /// <summary>The Preview's reads and pictures, each on a thread of its own, made once for every panel.</summary>
    private static readonly Lazy<StaWorker> s_previewReads = new(() => new StaWorker("Ferrolight preview reads"));
    private static readonly Lazy<StaWorker> s_previewCopies = new(() => new StaWorker("Ferrolight preview copies"));
    private static readonly Lazy<StaWorker> s_previewPictures = new(() => new StaWorker("Ferrolight preview pictures"));
    /// <summary>Makes the pictures of clipboard entries, one at a time, on a thread of its own.</summary>
    private static readonly Lazy<StaWorker> s_clipboardPictures = new(() => new StaWorker("Ferrolight clipboard pictures"));
    /// <summary>The side of an app's, file's or folder's icon in the Preview, as on the Mac.</summary>
    private const double PreviewIconSide = Tokens.Panel.PreviewIcon;
    private readonly PreviewLoader _preview;
    /// <summary>Whether the window was last sized and placed with the Preview on.</summary>
    private bool _placedWithPreview;
    /// <summary>What the Preview drew last, so a change elsewhere in the panel draws it again only when it changed.</summary>
    private PreviewShown? _drawnPreview;
    /// <summary>The icon the Preview draws large, so it fills in once fetched.</summary>
    private IconRequest? _previewIconRequest;

    /// <summary>The pictures made from icons, ready to draw, by icon and pixel size.</summary>
    private readonly LruCache<IconRequest, ImageSource> _images = new(Icons.Capacity);

    /// <summary>Where the rows listed now draw each icon, so an icon that arrives later fills just the rows that show it.</summary>
    private readonly Dictionary<IconKey, List<Border>> _iconHosts = [];

    /// <summary>Clipboard entries' own pictures, by entry and pixel size; null inside for one that could not be made.</summary>
    private readonly LruCache<(long Entry, int Size), IconImage?> _thumbnails = new(Icons.Capacity);

    /// <summary>Where the rows listed now draw each clipboard entry's own picture, as <see cref="_iconHosts"/> for icons.</summary>
    private readonly Dictionary<long, List<Border>> _thumbnailHosts = [];

    /// <summary>
    /// A whole clipboard entry by its id, read from the core, for its row's
    /// picture; null when it cannot be read. Called off the interface's thread.
    /// Without it, every entry shows its glyph.
    /// </summary>
    public Func<long, Copied?>? ReadClipboardEntry { get; set; }

    /// <summary>
    /// The window that was in front when the panel was last shown, which a
    /// clipboard entry chosen is pasted into; 0 before the panel is first shown.
    /// </summary>
    public nint ShownOver { get; private set; }

    /// <summary>The person's folders that Windows draws with icons of their own, such as Downloads; see <see cref="IconKey.For"/>.</summary>
    public IReadOnlySet<string> FoldersWithOwnIcons { get; set; } = new HashSet<string>();

    /// <summary>The user folder, from which Narrator reads where a file or folder is (<see cref="ResultText.SpokenFolder"/>); null if not known.</summary>
    public string? UserFolder { get; set; }

    /// <summary>The panel was shown, or hidden. Raised on the interface's thread.</summary>
    public event Action? Shown, Hidden;

    /// <summary>
    /// Reads a file or folder for its Preview: what the core decides, the type as
    /// File Explorer names it, and an image's size in pixels. Called on a thread of its own; the snapshot
    /// mode stands in for a file not downloaded with it.
    /// </summary>
    public Func<Result, PreviewRead> ReadForPreview { get; set; } = result =>
    {
        var preview = Core.ReadPreview(result.Locator);
        return new PreviewRead(preview, PreviewPictures.TypeName(result.Locator, result.Kind == Kind.Folder),
            preview.Shows == PreviewShows.Picture && PreviewPictures.IsImage(result.Locator) ? PixelsOf(result.Locator) : null);
    };

    /// <summary>How large the image at <paramref name="path"/> is, as its header says, turned as its camera noted; null if Windows cannot read it, as an SVG.</summary>
    private static (int Width, int Height)? PixelsOf(string path)
    {
        try
        {
            using var file = Windows.Storage.Streams.FileRandomAccessStream.OpenAsync(path, Windows.Storage.FileAccessMode.Read).AsTask().GetAwaiter().GetResult();
            var image = BitmapDecoder.CreateAsync(file).AsTask().GetAwaiter().GetResult();
            return ((int)image.OrientedPixelWidth, (int)image.OrientedPixelHeight);
        }
        catch (Exception)
        {
            return null;
        }
    }

    /// <summary>Makes Windows' picture of a file for the Preview, fitting a size in pixels; called on a thread of its own in a single-threaded apartment.</summary>
    public Func<string, (int Width, int Height), BgraImage?> PictureForPreview { get; set; } = (path, pixels) =>
        PreviewPictures.Make(path, pixels.Width, pixels.Height);

    public PanelWindow(SearchModel model)
    {
        InitializeComponent();
        _model = model;
        _field = new FieldSync(model);
        _model.Changed += Render;
        var previewWork = new PreviewWork(DispatcherQueue);
        _preview = new PreviewLoader(result => ReadForPreview(result), (path, pixels) => PictureForPreview(path, pixels), previewWork,
            id => ReadClipboardEntry?.Invoke(id), PictureOfCopied, _model.SnippetText);
        _preview.Changed += DrawPreview;
        // The colours of code are the theme's, and set as it is drawn.
        Root.ActualThemeChanged += (_, _) => { _drawnPreview = null; DrawPreview(); };
        // While no Result is selected, the Preview shows a Tip (ADR 0013).
        SetUpTips(previewWork);
        // What the empty field says, and its name to Narrator, until a chip changes them.
        ShowPlaceholder(null);
        Handle = Win32Interop.GetWindowFromWindowId(AppWindow.Id);

        var styles = Root.Resources;
        _rowStyle = Resource<Style>(styles, "RowStyle");
        _rowContentStyle = Resource<Style>(styles, "RowContentStyle");
        _rowIconStyle = Resource<Style>(styles, "RowIconStyle");
        _rowLeadStyle = Resource<Style>(styles, "RowLeadStyle");
        _rowNameStyle = Resource<Style>(styles, "RowNameStyle");
        _nameWithWords = Resource<DataTemplate>(styles, "NameWithWords");
        _rowEmphasisNameStyle = Resource<Style>(styles, "RowEmphasisNameStyle");
        _rowAnswerStyle = Resource<Style>(styles, "RowAnswerStyle");
        _rowSubtitleStyle = Resource<Style>(styles, "RowSubtitleStyle");
        _fixedWidthFont = Resource<FontFamily>(styles, "FixedWidthFont");
        _keyHintStyle = Resource<Style>(styles, "KeyHintStyle");
        _scopeTileStyle = Resource<Style>(styles, "ScopeTileStyle");
        // Their theme resources follow the theme as it changes, so they are looked up once.
        _inlineAnswerStyle = Resource<Style>(styles, "InlineAnswerStyle");
        _inlineAnswerSelectedStyle = Resource<Style>(styles, "InlineAnswerSelectedStyle");
        _previewGlyphStyle = Resource<Style>(styles, "PreviewGlyphStyle");
        _swatchStyle = Resource<Style>(styles, "SwatchStyle");

        AppWindow.Title = "Ferrolight";
        var presenter = OverlappedPresenter.Create();
        presenter.IsResizable = false;
        presenter.IsMaximizable = false;
        presenter.IsMinimizable = false;
        presenter.IsAlwaysOnTop = true;
        // A thin border and no title bar keep Windows 11's rounded corners and shadow.
        presenter.SetBorderAndTitleBar(true, false);
        AppWindow.SetPresenter(presenter);
        AppWindow.IsShownInSwitchers = false;
        WindowStyle.MakeToolWindow(Handle);
        // Not in the taskbar or Alt+Tab, but Task Manager and the like show it (#156).
        AppIcon.SetOn(Handle);
        SystemBackdrop = new DesktopAcrylicBackdrop();

        // Settings, Accessibility, Text size: the words grow, so the field and rows grow with them.
        TextScale = _uiSettings.TextScaleFactor;
        FieldRow.Height = new GridLength(PanelLayout.FieldHeightAt(TextScale));
        CorrectionLine.Height = PanelLayout.CorrectionHeightAt(TextScale);
        _uiSettings.TextScaleFactorChanged += (settings, _) => DispatcherQueue.TryEnqueue(() => ChangeTextScale(settings.TextScaleFactor));

        // Shown the first time, the panel's contents load only after the window is
        // activated, and a field not yet loaded refuses the keyboard: it takes it then.
        SearchBox.Loaded += (_, _) => FocusSearchField();
        SearchBox.CharacterReceived += (_, _) => _charactersReceived++;
        // A click on the answer drawn in the field copies it, as Enter does; one in the gap before it reaches the field.
        InlineAnswerText.Tapped += (_, _) => _model.Activate(0);
        // The field's width decides whether an answer fits: drawn again once it is known, and when it changes.
        FieldArea.SizeChanged += (_, _) => Render();
        // The Completion is drawn only while the caret ends the text, with nothing selected.
        SearchBox.SelectionChanged += (_, _) => DrawCompletion();
        Activated += OnActivated;
        // Alt+F4 hides the panel; quitting is in the notification-area menu.
        AppWindow.Closing += (_, args) =>
        {
            if (!AllowsClosing)
            {
                args.Cancel = true;
                HidePanel();
            }
        };
        Render();
    }

    /// <summary>The window's handle.</summary>
    public nint Handle { get; }

    /// <summary>Whether the panel is on screen.</summary>
    public bool IsShown => AppWindow.IsVisible;

    /// <summary>Whether clicking away hides the panel: off while it is being checked or rendered to pictures.</summary>
    public bool HidesWhenDeactivated { get; set; } = true;

    /// <summary>Runs each resize of the panel to fit its rows; --measure times it there, as the Mac's panel.resizing.</summary>
    internal Action<Action> Resizing { get; set; } = resize => resize();

    /// <summary>Set when the app quits, so closing the window is not turned into hiding it.</summary>
    public bool AllowsClosing { get; set; }

    /// <summary>How many times its usual size Windows draws text, as set in Settings, Accessibility, Text size (1 to 2.25).</summary>
    public double TextScale { get; private set; }

    /// <summary>Whether the search field has the keyboard.</summary>
    public bool SearchFieldHasKeyboard => SearchBox.FocusState != FocusState.Unfocused;

    /// <summary>How the panel last read Delete: the modifiers held, whether it was a repeat, and whether an input method was composing; for the self-check to say why a forget did not happen.</summary>
    public string LastDeleteKey { get; private set; } = "never pressed";

    /// <summary>The last action key read and the modifiers held with it, for the self-check's report.</summary>
    public string LastActionKey { get; private set; } = "never pressed";

    /// <summary>The modifiers held at the last Enter, for the self-check's report.</summary>
    public string LastEnterKey { get; private set; } = "never pressed";

    /// <summary>
    /// Raised for each key the panel reads, down or up, with the modifiers held as
    /// WinUI, this thread and Windows each have them, for the self-check's key trail (#121).
    /// </summary>
    public event Action<string>? KeyRead;

    /// <summary>How many times the panel has read Delete as a repeat, the key held down; for the self-check to know a held key reached it.</summary>
    public int DeleteRepeatsSeen { get; private set; }

    /// <summary>
    /// What the search field has received of what was typed: keys pressed,
    /// characters, its text, and whether an input method is composing; for the
    /// self-check to say where typed text stopped when it did not arrive.
    /// </summary>
    public string TypingSeen =>
        $"{_keysPressed} keys pressed, {_charactersReceived} characters received, text \"{SearchBox.Text}\", composing: {(_composing ? "yes" : "no")}, typing kept from being overwritten: {_field.TypingKept} times";

    /// <summary>Whether the search field is loaded, as it is once the window has first been activated.</summary>
    public bool SearchFieldIsLoaded => SearchBox.IsLoaded;

    /// <summary>Gives the search field the keyboard; false when WinUI refuses, as it does before the field is loaded.</summary>
    public bool FocusSearchField() => SearchBox.Focus(FocusState.Programmatic);

    /// <summary>The root of the panel's contents, which the snapshot mode renders.</summary>
    public FrameworkElement Contents => Root;

    /// <summary>Where the panel is on screen as seen, without the window's invisible borders.</summary>
    public PixelRect ClientArea => WindowStyle.ClientArea(Handle);

    /// <summary>The hotkey: shows the panel if hidden, hides it if shown.</summary>
    public void Toggle()
    {
        if (IsShown)
        {
            HidePanel();
        }
        else
        {
            ShowPanel();
        }
    }

    /// <summary>
    /// A click on the notification-area icon: toggles the panel as the hotkey
    /// does, except that the click which hid the panel by taking it away does
    /// not show it again (<see cref="IconClick"/>).
    /// </summary>
    public void ToggleFromIcon()
    {
        if (IsShown)
        {
            HidePanel();
        }
        else if (IconClick.ShowsPanel(_hiddenByClickingAwayAt, DateTimeOffset.Now))
        {
            ShowPanel();
        }
    }

    /// <summary>Shows the panel on the monitor the pointer is on, with the keyboard in its search field, whose text typing replaces.</summary>
    public void ShowPanel() => ShowPanel(selectsQuery: true);

    /// <summary>Shows the panel likewise; typing goes on after the text unless <paramref name="selectsQuery"/>.</summary>
    public void ShowPanel(bool selectsQuery)
    {
        _model.PanelShowing(DateTimeOffset.Now);
        // Ctrl may already be held, or let go while the panel was hidden.
        _model.ShowsRowShortcuts = ActionKeys.ShowsRowShortcuts(HeldModifiers());
        var (workArea, scale) = Monitors.UnderPointer();
        ShowAt(workArea, scale, selectsQuery);
    }

    /// <summary>Shows the panel placed for the monitor work area <paramref name="workArea"/> at <paramref name="scale"/>.</summary>
    public void ShowAt(PixelRect workArea, double scale, bool selectsQuery = true)
    {
        _workArea = workArea;
        _scale = scale;
        var place = Place();
        _placedWithPreview = _model.ShowsPreview;
        // The layout is the panel as seen: its client area, which the window's
        // invisible resize borders surround. It goes onto the monitor first, as
        // Windows rescales a window arriving on a monitor at another scale; it
        // is then sized, and moved so that its client area lands on the layout.
        AppWindow.Move(new PointInt32(place.X, place.Y));
        SetClientSize(place.Width, place.Height);
        MoveClientTo(place.X, place.Y);
        // Shown again while in front, it is still over the window it was shown over first.
        if (ForegroundApp.Window is var front && front != Handle)
        {
            ShownOver = front;
        }
        AppWindow.Show(true);
        Activate();
        WindowStyle.BringToFront(Handle);
        // Shown again while already in front, the window is not activated again, so the field is given the keyboard here too.
        FocusSearchField();
        if (selectsQuery)
        {
            SearchBox.SelectAll();
        }
        // Narrator reads the field as it gets the keyboard, so a selected row is read from the first change on.
        // An answer drawn after the Query is not what the field reads: it is read out once the field has been.
        // So is what failed, when the panel is shown again to say it, and what a hotkey shows.
        _announced = _answerInField && _model.SelectedIndex == 0 || _model.Failure is not null || _model.ShowsAlone ? null : _model.Selected;
        DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, Announce);
        BringSelectedIntoView();
        Shown?.Invoke();
    }

    /// <summary>Draws the panel in <paramref name="theme"/>, as general.theme says; Default follows Windows.</summary>
    public void ApplyTheme(ElementTheme theme) => Root.RequestedTheme = theme;

    /// <summary>The theme the panel is drawn in now; for the checks.</summary>
    public ElementTheme DrawnTheme => Root.ActualTheme;

    /// <summary>Hides the panel, keeping it ready to show again.</summary>
    public void HidePanel() => Hide(clickedAway: false);

    /// <summary>A solid background in place of the acrylic, for pictures that are the same on every machine.</summary>
    public void UseSolidBackground()
    {
        SystemBackdrop = null;
        Root.Background = Resource<Brush>(Application.Current.Resources, "SolidBackgroundFillColorBaseBrush");
    }

    /// <summary>The acrylic backdrop, as the panel normally has.</summary>
    public void UseAcrylic()
    {
        // Transparent rather than none, so the pointer over the panel is seen everywhere (Flick watches it).
        Root.Background = new SolidColorBrush(Colors.Transparent);
        SystemBackdrop = new DesktopAcrylicBackdrop();
    }

    private void Hide(bool clickedAway)
    {
        if (!IsShown)
        {
            return;
        }
        var now = DateTimeOffset.Now;
        AppWindow.Hide();
        _hiddenByClickingAwayAt = clickedAway ? now : null;
        _model.PanelHidden(now);
        // What was read for the Preview is forgotten, and the Tip goes: nothing moves while hidden.
        _preview.Show(null);
        _tips?.PanelHidden();
        Hidden?.Invoke();
    }

    /// <summary>
    /// The resource <paramref name="key"/> as a <typeparamref name="T"/>. It is
    /// converted as the XAML compiler's own code converts, with As: in the app as
    /// published, compiled ahead of time, a C# cast of a WinRT object read back as
    /// an object fails when nothing else in the app made its class known.
    /// </summary>
    private static T Resource<T>(ResourceDictionary resources, string key) => resources[key].As<T>();

    /// <summary>The panel's place for the rows it lists now, on the monitor it was last shown on.</summary>
    private PixelRect Place() =>
        PanelLayout.Place(_workArea, _scale, _rows.Count, TextScale, correcting: CorrectionShown.Length > 0, showsPreview: _model.ShowsPreview);

    /// <summary>Where the panel is placed for the rows it lists now, as seen; for the self-check to compare with where Windows put it.</summary>
    internal PixelRect Placement => Place();

    /// <summary>The scale of the monitor the panel was last shown on.</summary>
    internal double DisplayScale => _scale;

    /// <summary>How many rows the panel lists now; for the self-check.</summary>
    internal int RowCount => _rows.Count;

    /// <summary>Whether an answer is drawn in the search field now, after the Query; for the self-check.</summary>
    public bool ShowsAnswerInField => _answerInField;

    /// <summary>Where the answer drawn in the field was placed, and why, in words for the screenshots' notes; empty when none is.</summary>
    public string AnswerPlacement => _placement is { } at
        ? $"the Query's text starts at {at.Text.X:0.#},{at.Text.Y:0.#} in a line {at.Text.Height:0.#} high and ends at {at.QueryEnd:0.#}; "
            + $"the answer is {at.Width:0.#}×{at.Height:0.#} after a gap of {at.Gap:0.#}; the field's room ends at {at.Right:0.#} of {at.FieldWidth:0.#}; "
            + $"the note is {at.NoteWidth:0.#} wide"
        : "";

    /// <summary>How wide the gap left between the Query and the answer drawn after it is; 0 when none is drawn. For the screenshots' checks.</summary>
    internal double AnswerGap => _placement?.Gap ?? 0;

    /// <summary>The Scope whose glyph is drawn before the field, such as "Files"; empty while the magnifying glass is.</summary>
    public string ChipText => _shownChip?.Label ?? "";

    /// <summary>The glyph drawn before the field: the Scope's, or the magnifying glass.</summary>
    internal string FieldGlyphShown => FieldGlyph.Glyph;

    /// <summary>What is drawn at the field's right: the Scope's name, once words are typed, or the offer to undo a delete; empty while neither is.</summary>
    internal string FieldNoteShown => FieldNote.Text;

    /// <summary>What the search field holds now.</summary>
    public string FieldShows => SearchBox.Text;

    /// <summary>What the search field says while it is empty, such as "Search files".</summary>
    public string PlaceholderShown => SearchBox.PlaceholderText;

    /// <summary>The Correction named above the rows, such as "calculator"; empty when none is.</summary>
    public string CorrectionShown => CorrectionLine.Visibility == Visibility.Visible ? CorrectionWord.Text : "";

    /// <summary>The Completion drawn after the field's text, such as "minal"; empty when none is.</summary>
    public string CompletionShown => CompletionText.Visibility == Visibility.Visible ? CompletionText.Text : "";

    /// <summary>Whether the Completion is underlined, as in a contrast theme; for the screenshots' checks.</summary>
    internal bool CompletionUnderlined => CompletionText.TextDecorations.HasFlag(TextDecorations.Underline);

    /// <summary>Where the Completion drawn after the text was placed, in words for the screenshots' notes; empty when none is.</summary>
    public string CompletionPlacement => _completionPlacement is { } at && CompletionShown.Length > 0
        ? $"the text ends at {at.TextEnd:0.#}, where the Completion starts, {at.Width:0.#} wide; the field's room ends at {at.Right:0.#}"
        : "";

    /// <summary>Whether the Completion drawn starts where the text ends and ends clear of the field's room end; for the screenshots' checks.</summary>
    internal bool CompletionPlacedAfterText => _completionPlacement is { } at && CompletionShown.Length > 0
        && Math.Abs(Canvas.GetLeft(CompletionText) - at.TextEnd) < 0.5
        && at.TextEnd + at.Width <= at.Right;

    /// <summary>What the field draws after the Query and its gap, such as "= 138", and the note at its right; empty when none.</summary>
    public (string Answer, string Note) AnswerInField => ShowsAnswerInField
        ? (InlineAnswerText.Text, InlineNoteText.Visibility == Visibility.Visible ? InlineNoteText.Text : "")
        : ("", "");

    /// <summary>
    /// Makes the client area, the panel as seen, <paramref name="width"/> by
    /// <paramref name="height"/> physical pixels. The outer window is resized by
    /// the difference Windows itself reports, rather than by AppWindow.ResizeClient,
    /// which counts a title bar this window does not have.
    /// </summary>
    private void SetClientSize(int width, int height) => Ui.SetClientSize(this, width, height);

    /// <summary>Moves the window so that its client area's top left is at (<paramref name="x"/>, <paramref name="y"/>).</summary>
    private void MoveClientTo(int x, int y) => Ui.MoveClientTo(this, x, y);

    private void ChangeTextScale(double textScale)
    {
        TextScale = textScale;
        FieldRow.Height = new GridLength(PanelLayout.FieldHeightAt(TextScale));
        CorrectionLine.Height = PanelLayout.CorrectionHeightAt(TextScale);
        // Every row is made again at its new height.
        _listed = null;
        Render();
    }

    /// <summary>
    /// Where app, file and folder rows get their icons. Without it, as in the
    /// snapshot mode, every row draws its Kind's glyph, so pictures are the same
    /// on every machine.
    /// </summary>
    public Icons? Icons
    {
        get => _icons;
        set
        {
            if (_icons is not null)
            {
                _icons.Loaded -= OnIconLoaded;
            }
            _icons = value;
            if (_icons is not null)
            {
                _icons.Loaded += OnIconLoaded;
            }
            _listed = null;
            Render();
        }
    }

    /// <summary>
    /// Draws what the model holds: the Query in the field, an answer after it if
    /// one fits, and the rows, made again only when the Results are new or the
    /// first one moves between the field and its row.
    /// </summary>
    private void Render()
    {
        switch (_field.Draw(SearchBox.Text))
        {
            case FieldDraw.TellModel:
                // Typed a moment ago, and the field has not said so yet: the model
                // has been told, and was drawn again from it, keeping what was typed.
                return;
            case FieldDraw.ShowQuery:
                // The model changed its Query, or a chip was made from what was typed: the caret goes after the text.
                SearchBox.Text = _model.FieldText;
                SearchBox.SelectionStart = SearchBox.Text.Length;
                break;
        }
        DrawChip();
        OfferUndo();
        DrawCorrection();
        var inField = DrawAnswerInField();
        if (_model.ActionList is { } list)
        {
            // What can be done with the selected Result, in place of the rows.
            if (_listedActions != (list.Result, list.IsOpenWith))
            {
                ListActions(list);
            }
            DrawCompletion();
            ShowEntrySelection(list);
            PlacePreview();
            return;
        }
        if (_listedActions is not null || !ReferenceEquals(_listed, _model.Results) || inField != _answerInField
            || !ReferenceEquals(_listedConfirming, _model.Confirming) || !ReferenceEquals(_listedFailure, _model.Failure))
        {
            ListResults(inField);
        }
        DrawCompletion();
        ShowRowShortcuts();
        ShowSelection();
        PlacePreview();
    }

    /// <summary>
    /// Gives the Preview its place at the Results' right while it is on and a row
    /// is listed, and tells the loader what it is about; turned on or off while
    /// the panel shows, the panel widens or narrows about its middle (ADR 0012).
    /// </summary>
    private void PlacePreview()
    {
        var shows = _model.ShowsPreview;
        if (shows != _placedWithPreview)
        {
            _placedWithPreview = shows;
            if (IsShown)
            {
                var place = Place();
                Resizing(() =>
                {
                    SetClientSize(place.Width, place.Height);
                    MoveClientTo(place.X, place.Y);
                });
            }
        }
        var hasPlace = shows && _rows.Count > 0;
        // Before it is first placed, as when rendered to a picture, it has its full width.
        var width = PanelLayout.Widths(shows, _workArea.Width > 0 ? Place().Width / _scale : double.PositiveInfinity).Preview;
        PreviewColumn.Width = new GridLength(hasPlace ? width : 0);
        PreviewPane.Visibility = hasPlace ? Visibility.Visible : Visibility.Collapsed;
        _preview.PicturePixels = PanelLayout.PicturePixels(_scale);
        _preview.Show(hasPlace ? _model.PreviewedResult : null);
        PlaceTip(hasPlace);
        DrawPreview();
        DrawTip();
    }

    /// <summary>
    /// Draws what the Preview shows: the picture, the text, or the icon or glyph
    /// large; the name; and an app's, file's or folder's details, which keep their
    /// lines while they are read. Narrator reads it as one element.
    /// </summary>
    private void DrawPreview()
    {
        var shown = PreviewPane.Visibility == Visibility.Visible ? _preview.Shown : null;
        if (ReferenceEquals(shown, _drawnPreview) && (shown is not null || PreviewName.Text.Length == 0))
        {
            return;
        }
        _drawnPreview = shown;
        PreviewPicture.Visibility = Visibility.Collapsed;
        PreviewPicture.Source = null;
        PreviewIcon.Visibility = Visibility.Collapsed;
        PreviewIcon.Child = null;
        PreviewColour.Visibility = Visibility.Collapsed;
        PreviewScroller.Visibility = PreviewScrollHint.Visibility = Visibility.Collapsed;
        PreviewPieces.Children.Clear();
        _pieces.Clear();
        _longText = null;
        // Only a text takes the wheel; the rest of the Preview lets it through.
        PreviewPane.IsHitTestVisible = shown?.Content == PreviewContent.Text;
        _previewIconRequest = null;
        if (shown is null)
        {
            PreviewName.Text = "";
            PreviewDetails.Text = PreviewChanged.Text = PreviewOrigin.Text = "";
            AutomationProperties.SetName(PreviewPane, TipNow is { } tip ? TipPicture.Spoken(tip) : "");
            return;
        }
        var result = shown.Result;
        var details = PreviewText.Lines(shown, CultureInfo.CurrentCulture, TimeZoneInfo.Local, DateTimeOffset.Now);
        PreviewName.Text = result.Entry is null ? PreviewText.Name(result) : shown.Heading;
        // A line read later keeps its room meanwhile, so the name above it does not move.
        var room = result.Kind is Kind.App or Kind.File or Kind.Folder ? 2 : details.Count;
        var lines = new[] { PreviewDetails, PreviewChanged, PreviewOrigin };
        for (var i = 0; i < lines.Length; i++)
        {
            lines[i].Text = i < details.Count ? details[i] : " ";
            lines[i].Visibility = i < room ? Visibility.Visible : Visibility.Collapsed;
        }
        // A Quicklink's address is shown whole: it says where Enter goes.
        var isAddress = result.Kind == Kind.Quicklink;
        PreviewDetails.TextWrapping = isAddress ? TextWrapping.Wrap : TextWrapping.NoWrap;
        PreviewDetails.MaxLines = isAddress ? PreviewText.MostAddressLines : 1;
        var spoken = new List<string>();
        if (result.Entry is not null && shown.Heading.Length > 0 && shown.Heading != PreviewText.Name(result))
        {
            spoken.Add(shown.Heading);
        }
        switch (shown.Content)
        {
            case PreviewContent.Icon:
                PreviewIcon.Child = LargeIcon(shown.Details?.Preview.IsGone == true ? result : shown.File ?? result);
                PreviewIcon.Visibility = Visibility.Visible;
                break;
            case PreviewContent.Picture when shown.Picture is BgraImage picture:
                var bitmap = SoftwareBitmap.CreateCopyFromBuffer(picture.Pixels.AsBuffer(), BitmapPixelFormat.Bgra8, picture.Width, picture.Height, BitmapAlphaMode.Premultiplied);
                var source = new SoftwareBitmapSource();
                _ = source.SetBitmapAsync(bitmap);
                PreviewPicture.Source = source;
                // Never drawn larger than it was made.
                PreviewPicture.MaxWidth = picture.Width / _scale;
                PreviewPicture.MaxHeight = picture.Height / _scale;
                PreviewPicture.Visibility = Visibility.Visible;
                break;
            case PreviewContent.Text:
                _longText = shown.Text;
                _nextPiece = 0;
                AddPiece();
                PreviewScroller.ChangeView(null, 0, null, disableAnimation: true);
                PreviewScroller.Visibility = Visibility.Visible;
                // Laid out now, as a text as tall as the one before it raises no change of size.
                PreviewScroller.UpdateLayout();
                FollowScroll();
                break;
            case PreviewContent.Colour when result.Entry is { } entry:
                PreviewSwatch.Background = Brush(entry.Colour);
                spoken.AddRange(DrawNotations(entry.Colour));
                PreviewColour.Visibility = Visibility.Visible;
                break;
        }
        AutomationProperties.SetName(PreviewPane, PreviewText.Spoken(PreviewText.Name(result), spoken.Concat(details).ToArray()));
    }

    /// <summary>The text the Preview shows, and where the piece after those laid out starts; null while it shows none.</summary>
    private string? _longText;
    private int _nextPiece;

    /// <summary>Lays out the next piece of the text under the ones before it (ADR 0016).</summary>
    private void AddPiece()
    {
        if (_longText is not { } text)
        {
            return;
        }
        var start = _nextPiece;
        var (piece, next) = PreviewText.Piece(text, start);
        _nextPiece = next;
        var block = new TextBlock { Text = piece, FontSize = Tokens.Font.Caption, TextWrapping = TextWrapping.Wrap };
        if (_drawnPreview?.IsFixedWidth == true)
        {
            block.FontFamily = _fixedWidthFont;
        }
        PreviewPieces.Children.Add(block);
        _pieces.Add((start, -1, -1));
    }

    /// <summary>Where each piece starts in the text, how many of its characters are drawn whole, and where those half faded end; -1 until it is drawn.</summary>
    private readonly List<(int Start, int Whole, int Half)> _pieces = [];

    /// <summary>
    /// Draws the code in a piece in its colours, and what is after its first
    /// <paramref name="whole"/> characters fainter, more so after <paramref name="half"/>.
    /// </summary>
    private void Ink(TextBlock piece, int start, int whole, int half)
    {
        piece.TextHighlighters.Clear();
        // A contrast theme's text has one colour (rule C10).
        var code = _accessibility.HighContrast ? [] : _drawnPreview?.Code ?? [];
        var ink = (PreviewName.Foreground as SolidColorBrush)?.Color ?? default;
        // A highlighter for each colour, not a Run for each part, of which a piece has hundreds.
        // Solid ones: a gradient on a highlighter ends the app, and on the text is not drawn.
        foreach (var (from, to, opacity) in new[] { (0, whole, 1.0), (whole, half, 2 / 3.0), (half, piece.Text.Length, 1 / 3.0) })
        {
            var colours = new Dictionary<Windows.UI.Color, TextHighlighter>();
            var at = from;
            foreach (var part in PreviewText.Parts(code, start + from, to - from))
            {
                Draw(ink, at, from + part.Start);
                at = from + part.Start + part.Length;
                Draw(CodeColour(part.Kind), from + part.Start, at);
            }
            Draw(ink, at, to);

            void Draw(Windows.UI.Color colour, int first, int end)
            {
                if (end <= first || (colour == ink && opacity == 1))
                {
                    return;
                }
                if (!colours.TryGetValue(colour, out var highlighter))
                {
                    var faded = Windows.UI.Color.FromArgb((byte)(colour.A * opacity), colour.R, colour.G, colour.B);
                    highlighter = colours[colour] = new TextHighlighter { Foreground = new SolidColorBrush(faded), Background = new SolidColorBrush(Microsoft.UI.Colors.Transparent) };
                    piece.TextHighlighters.Add(highlighter);
                }
                highlighter.Ranges.Add(new TextRange { StartIndex = first, Length = end - first });
            }
        }
    }

    /// <summary>How many of <paramref name="piece"/>'s characters are on lines that end above <paramref name="y"/>, looked for by halves.</summary>
    private static int CharactersAbove(TextBlock piece, double y)
    {
        var (low, high) = (0, piece.Text.Length);
        while (low < high)
        {
            var middle = (low + high) / 2;
            // The text's start and its run's count as two positions before the first character.
            if (piece.ContentStart.GetPositionAtOffset(middle + 2, LogicalDirection.Forward) is { } at && at.GetCharacterRect(LogicalDirection.Forward).Bottom <= y)
            {
                low = middle + 1;
            }
            else
            {
                high = middle;
            }
        }
        return low;
    }

    /// <summary>What a part of code is drawn in, in the theme the panel is drawn in.</summary>
    private Windows.UI.Color CodeColour(CodeKind kind)
    {
        var (light, dark) = kind switch
        {
            CodeKind.Comment => (Tokens.Color.Code.Comment.Light, Tokens.Color.Code.Comment.Dark),
            CodeKind.String => (Tokens.Color.Code.String.Light, Tokens.Color.Code.String.Dark),
            CodeKind.Number => (Tokens.Color.Code.Number.Light, Tokens.Color.Code.Number.Dark),
            _ => (Tokens.Color.Code.Keyword.Light, Tokens.Color.Code.Keyword.Dark),
        };
        return TokenResources.Colour(Root.ActualTheme == ElementTheme.Dark ? dark : light, 1);
    }

    private void OnPreviewScrolled(object? sender, ScrollViewerViewChangedEventArgs e) => FollowScroll();

    // The first text shown is laid out before its Preview has a height.
    private void OnPreviewSized(object sender, SizeChangedEventArgs e) => FollowScroll();

    /// <summary>
    /// Keeps a screenful more than is seen laid out, a piece at a time: each one
    /// added sizes the pieces again, which calls this again. Says how to scroll
    /// while there is more below.
    /// </summary>
    private void FollowScroll()
    {
        if (_longText is not { } text || PreviewScroller.ActualHeight <= 0)
        {
            return;
        }
        var below = PreviewPieces.ActualHeight - PreviewScroller.VerticalOffset - PreviewScroller.ActualHeight;
        if (_nextPiece < text.Length && below < PreviewScroller.ActualHeight)
        {
            AddPiece();
        }
        var hasMore = _nextPiece < text.Length || below > 1;
        PreviewScrollHint.Text = PreviewText.ScrollHint;
        PreviewScrollHint.Visibility = hasMore ? Visibility.Visible : Visibility.Collapsed;
        FadeEnd(hasMore && !_accessibility.HighContrast);
    }

    /// <summary>
    /// Fades the text out at the bottom while there is more below: by the text's
    /// own colour, as the panel behind it is see-through. Not in a contrast theme
    /// (rule C5), where the hint alone says so.
    /// </summary>
    private void FadeEnd(bool fades)
    {
        var end = PreviewScroller.VerticalOffset + PreviewScroller.ActualHeight;
        for (var i = 0; i < _pieces.Count; i++)
        {
            var piece = (TextBlock)PreviewPieces.Children[i];
            var top = piece.ActualOffset.Y;
            // Not laid out yet, or below what is seen: drawn once it is scrolled to.
            if (piece.ActualHeight <= 0 || top >= end)
            {
                continue;
            }
            var start = end - Tokens.Panel.PreviewFade - top;
            var (whole, half) = (piece.Text.Length, piece.Text.Length);
            if (fades && piece.ActualHeight > start)
            {
                whole = CharactersAbove(piece, start);
                // Far enough down that a line, about 14 high, always ends between the two.
                half = CharactersAbove(piece, start + Tokens.Panel.PreviewFade * 3 / 4);
            }
            if ((whole, half) != (_pieces[i].Whole, _pieces[i].Half))
            {
                Ink(piece, _pieces[i].Start, whole, half);
                _pieces[i] = (_pieces[i].Start, whole, half);
            }
        }
    }

    /// <summary>Scrolls the text by what is seen less a line, down or up; false when none is shown or all of it is seen.</summary>
    internal bool ScrollPreview(bool down)
    {
        if (_longText is null || PreviewScroller.ScrollableHeight <= 0)
        {
            return false;
        }
        const double Line = Tokens.Font.Caption * 2;
        var step = Math.Max(PreviewScroller.ActualHeight - Line, Line);
        var to = Math.Clamp(PreviewScroller.VerticalOffset + (down ? step : -step), 0, PreviewScroller.ScrollableHeight);
        PreviewScroller.ChangeView(null, to, null, disableAnimation: true);
        return true;
    }

    /// <summary>Writes the colour each way under its swatch; returns what was written.</summary>
    private IReadOnlyList<string> DrawNotations(uint colour)
    {
        PreviewNotations.Children.Clear();
        PreviewNotations.RowDefinitions.Clear();
        var written = new List<string>();
        foreach (var (label, notation) in PreviewText.Notations)
        {
            var row = PreviewNotations.RowDefinitions.Count;
            PreviewNotations.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            var text = Core.WriteColour(colour, notation);
            written.Add(text);
            var name = new TextBlock { Style = _rowSubtitleStyle, Text = label };
            var value = new TextBlock { Text = text, FontFamily = _fixedWidthFont, FontSize = Tokens.Font.Caption, TextTrimming = TextTrimming.CharacterEllipsis };
            Grid.SetRow(name, row);
            Grid.SetRow(value, row);
            Grid.SetColumn(value, 1);
            PreviewNotations.Children.Add(name);
            PreviewNotations.Children.Add(value);
        }
        return written;
    }

    /// <summary>A copied image as large as <paramref name="box"/> allows, in pixels, never larger than it is; null if Windows cannot read it. Made off the interface's thread.</summary>
    private static BgraImage? PictureOfCopied(byte[] encoded, (int Width, int Height) box)
    {
        if (ImageCodec.Decode(encoded) is not { } image)
        {
            return null;
        }
        var side = ClipboardImages.LongestSideIn(box, image.Width, image.Height);
        var (width, height, bgra) = ClipboardImages.Thumbnail(image.Width, image.Height, image.Bgra, side);
        return new BgraImage(bgra, width, height);
    }

    /// <summary>The Result's icon large, as its row draws it, asking for it at this size if not fetched; its glyph until then and for anything with no icon.</summary>
    private UIElement LargeIcon(Result result)
    {
        if (_icons is not null && IconKey.For(result, FoldersWithOwnIcons) is IconKey key)
        {
            var request = new IconRequest(key, (int)Math.Round(PreviewIconSide * _scale));
            _previewIconRequest = request;
            if (_icons.TryGet(key, request.Size, out var fetched))
            {
                if (fetched is not null)
                {
                    return PreviewIconImage(request, fetched);
                }
            }
            else
            {
                _icons.Request(key, request.Size);
            }
        }
        // A copied image's small picture, as its row draws it, until the large one is made.
        if (result.Entry is { HasPicture: true } copied && _thumbnails.TryGet((copied.Id, IconSize.For(_scale)), out var small) && small is not null)
        {
            var image = Thumbnail(small);
            image.Width = image.Height = PreviewIconSide;
            return image;
        }
        return new FontIcon { Style = _previewGlyphStyle, Glyph = Glyphs.For(result) };
    }

    private Image PreviewIconImage(IconRequest request, IconImage icon)
    {
        var image = Picture(request, icon);
        image.Width = image.Height = PreviewIconSide;
        return image;
    }

    /// <summary>What the Preview shows now, for the screenshots' and the self-check's checks; null while it has no place or shows nothing.</summary>
    internal PreviewShown? PreviewNow => PreviewPane.Visibility == Visibility.Visible ? _preview.Shown : null;

    /// <summary>Whether the Preview has its place now, and how wide it is drawn.</summary>
    internal (bool HasPlace, double Width) PreviewPlace => (PreviewPane.Visibility == Visibility.Visible, PreviewPane.ActualWidth);

    /// <summary>What Narrator reads of the Preview; empty while it shows nothing.</summary>
    internal string PreviewSpoken => AutomationProperties.GetName(PreviewPane);

    /// <summary>The words the Preview draws under its picture: the name, then each line of details drawn.</summary>
    internal IReadOnlyList<string> PreviewWordsShown =>
        new[] { PreviewName.Text, PreviewDetails.Visibility == Visibility.Visible ? PreviewDetails.Text : "", PreviewChanged.Visibility == Visibility.Visible ? PreviewChanged.Text : "",
                PreviewOrigin.Visibility == Visibility.Visible ? PreviewOrigin.Text : "", PreviewScrollHint.Visibility == Visibility.Visible ? PreviewScrollHint.Text : "" }
            .Where(text => text.Trim().Length > 0).ToArray();

    /// <summary>Whether a Quicklink's address fits in its lines, uncut.</summary>
    internal bool PreviewAddressIsWhole => !PreviewDetails.IsTextTrimmed;

    /// <summary>Whether all of the text has been laid out and scrolled to.</summary>
    internal bool PreviewReadToTheEnd => _longText is { } text && _nextPiece >= text.Length && PreviewScrollHint.Visibility == Visibility.Collapsed;

    /// <summary>How long drawing and laying out what the Preview shows takes, in milliseconds, drawn again now.</summary>
    internal double TimePreview()
    {
        _drawnPreview = null;
        var started = System.Diagnostics.Stopwatch.GetTimestamp();
        DrawPreview();
        Root.UpdateLayout();
        return System.Diagnostics.Stopwatch.GetElapsedTime(started).TotalMilliseconds;
    }

    /// <summary>The Preview's reads, pictures and timers: three threads of their own, and the panel's thread.</summary>
    private sealed class PreviewWork(Microsoft.UI.Dispatching.DispatcherQueue queue) : IPreviewWork
    {
        public void Read(Action work) => s_previewReads.Value.Run(work);

        public void ReadCopy(Action work) => s_previewCopies.Value.Run(work);

        public void MakePicture(Action work) => s_previewPictures.Value.Run(work);

        public void OnInterface(Action act) => queue.TryEnqueue(() => act());

        public IDisposable After(TimeSpan delay, Action act)
        {
            var timer = queue.CreateTimer();
            timer.Interval = delay;
            timer.IsRepeating = false;
            timer.Tick += (_, _) =>
            {
                timer.Stop();
                act();
            };
            timer.Start();
            return new Stopper(timer);
        }

        private sealed class Stopper(Microsoft.UI.Dispatching.DispatcherQueueTimer timer) : IDisposable
        {
            public void Dispose() => timer.Stop();
        }
    }

    /// <summary>
    /// Draws the first Result after the Query, past the gap, when it is an answer
    /// that may be drawn there and fits, with its note at the field's right when
    /// that fits too, clear of the button that empties the field; hides them
    /// otherwise. Returns whether the answer is drawn. Measured again only when
    /// the field's text, the answer, the field's width or the text's size changed,
    /// or the field's room did: not as the arrows move the selection.
    /// </summary>
    private bool DrawAnswerInField()
    {
        if (InlineAnswer.Candidate(_model.Results, _model.Query) is not Result answer
            || SearchBox.Text != _model.FieldText
            || FieldArea.ActualWidth <= 0)
        {
            _answerFitting.Forget();
            HideAnswerInField();
            return false;
        }
        // When it could not be copied, that is said where its note is: it has no row.
        var note = _model.Failure is { } failure && _model.SelectedIndex == 0 ? failure.What : answer.Note;
        var key = KeyAfterText(answer.Name, note);
        if (_answerFitting.Knows(key))
        {
            return _answerFitting.Fits;
        }
        var (text, end, right) = MeasureFieldText();
        // The gap is the Query's, so a click in it places the caret: the answer starts after it.
        var gap = Measured(_measure, InlineAnswer.QueryGap).Width;
        // Measured in the never-shown block too: a collapsed one measures as nothing.
        var shown = InlineAnswer.Shown(answer);
        var size = Measured(_measure, shown);
        if (!_answerFitting.Keep(key, InlineAnswer.Fits(end, gap + size.Width, right)))
        {
            HideAnswerInField();
            return false;
        }
        PlaceAfterText(InlineAnswerText, shown, end + gap, text, size.Height);
        AutomationProperties.SetName(InlineAnswerText, answer.Name);
        AutomationProperties.SetHelpText(InlineAnswerText, note);
        InlineAnswerText.Visibility = Visibility.Visible;

        InlineNoteText.Text = note;
        InlineNoteText.Margin = new Thickness(0, 0, FieldArea.ActualWidth - right, 0);
        // Shown before it is measured, as a collapsed block measures as nothing; its size counts its margin.
        InlineNoteText.Visibility = Visibility.Visible;
        InlineNoteText.Measure(Unbounded);
        var noteWidth = InlineNoteText.DesiredSize.Width - InlineNoteText.Margin.Left - InlineNoteText.Margin.Right;
        InlineNoteText.Visibility = note.Length > 0 && InlineAnswer.NoteFits(end + gap + size.Width, noteWidth, right)
            ? Visibility.Visible
            : Visibility.Collapsed;
        _placement = new AnswerMeasures(text, end, gap, size.Width, size.Height, right, FieldArea.ActualWidth, noteWidth);
        return true;
    }

    /// <summary>
    /// Shows the Scope the Query is narrowed to as its own glyph on a tile before
    /// the field, in the magnifying glass's place; the empty field then says what it searches ("Search files"), which is
    /// also the field's name to Narrator, and once words are typed the Scope's name
    /// is drawn at the field's right. Narrator is told when a chip is made or
    /// removed while the panel is shown, not when only the spaces around the
    /// Scope's name change.
    /// </summary>
    private void DrawChip()
    {
        var chip = _model.Chip;
        var note = SearchField.Note(SearchBox.Text, chip, _model.DeletedToUndo);
        if (FieldNote.Text != note)
        {
            FieldNote.Text = note;
            FieldNote.Visibility = note.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
            // The field is narrower or wider now.
            ForgetWhatFitted();
        }
        if (chip == _shownChip)
        {
            return;
        }
        var before = _shownChip;
        _shownChip = chip;
        FieldGlyph.Glyph = chip is null ? ScopeGlyphs.Unknown : ScopeGlyphs.For(chip.Label);
        ScopeTile.Style = chip is null ? null : _scopeTileStyle;
        ShowPlaceholder(chip);
        // The field is narrower or wider now: the answer and the Completion are measured again.
        ForgetWhatFitted();
        if (IsShown)
        {
            if (SearchField.ChipChangeAnnouncement(before, chip) is string said)
            {
                Tell(said, "Ferrolight.Scope");
            }
        }
    }

    /// <summary>Has Narrator read <paramref name="text"/> out, whatever it is told after; <paramref name="id"/> names what it is about.</summary>
    internal void Tell(string text, string id)
    {
        var peer = FrameworkElementAutomationPeer.FromElement(SearchBox) ?? FrameworkElementAutomationPeer.CreatePeerForElement(SearchBox);
        peer?.RaiseNotificationEvent(AutomationNotificationKind.Other, AutomationNotificationProcessing.ImportantAll, text, id);
    }

    /// <summary>
    /// Offers to undo a delete for a few seconds, counted again from each delete and
    /// each undo while there is more to undo (rulebook, E12).
    /// </summary>
    private void OfferUndo()
    {
        var offered = _undosOffered;
        _undosOffered = _model.DeletedToUndo;
        if (_undosOffered == offered)
        {
            return;
        }
        _undoOffer?.Dispose();
        _undoOffer = _undosOffered > 0 ? _after!(Tokens.Motion.Message.Reads, _model.ForgetDeleted) : null;
        if (_undosOffered > offered)
        {
            Tell(SearchField.UndoOffer, "Ferrolight.Undo");
        }
    }

    /// <summary>
    /// Ctrl+Z: whether it undid a delete. A repeat of a press that did is taken too,
    /// so held down it does not go on to undo what was typed.
    /// </summary>
    private bool UndoesDelete(bool repeated) => _undidDelete = repeated ? _undidDelete : _model.UndoDelete();

    /// <summary>
    /// Draws the Completion in grey right after the field's text, while it is
    /// wanted there (<see cref="InlineCompletion.Wanted"/>) and fits before the
    /// button that empties the field; hides it otherwise. Narrator finds what Tab
    /// would make the text in the field's help text. Measured again only when the
    /// text, the Completion, the field's width or the text's size changed: not as
    /// the caret moves.
    /// </summary>
    private void DrawCompletion()
    {
        var completion = _model.Completion;
        if (!InlineCompletion.Wanted(completion, _answerInField, SearchBox.SelectionStart, SearchBox.SelectionLength, SearchBox.Text.Length, _composing)
            || SearchBox.Text != _model.FieldText
            || FieldArea.ActualWidth <= 0)
        {
            HideCompletion();
            return;
        }
        var key = KeyAfterText(completion);
        if (_completionFitting.Knows(key))
        {
            if (_completionFitting.Fits)
            {
                ShowCompletion();
            }
            return;
        }
        var (text, end, right) = MeasureFieldText();
        var size = Measured(_measure, completion);
        if (!_completionFitting.Keep(key, InlineCompletion.Fits(end, size.Width, right)))
        {
            HideCompletion();
            return;
        }
        PlaceAfterText(CompletionText, completion, end, text, size.Height);
        _completionPlacement = new CompletionMeasures(end, size.Width, right);
        ShowCompletion();
    }

    /// <summary>
    /// What decides where <paramref name="drawn"/>, with <paramref name="note"/>
    /// at the field's right if any, goes after what the field holds now, and
    /// whether it fits.
    /// </summary>
    private AfterTextKey KeyAfterText(string drawn, string note = "") =>
        new(SearchBox.Text, drawn, note, FieldArea.ActualWidth, TextScale, Root.XamlRoot?.RasterizationScale ?? 1.0);

    /// <summary>
    /// Where the field's text is laid out, where it ends, and where the room
    /// after it ends: measured in the field's own font from where its text
    /// starts, once the field has laid out what it holds now. (The caret
    /// rectangle the field reports is not in the field's own place.) Leaves
    /// <see cref="_measure"/> in the field's font, for measuring what goes after.
    /// </summary>
    private (global::Windows.Foundation.Rect Text, double End, double Right) MeasureFieldText()
    {
        SearchBox.UpdateLayout();
        var text = TextArea();
        Typeset(_measure);
        var end = text.X + Measured(_measure, SearchBox.Text).Width;
        return (text, end, AnswerRoomEnd());
    }

    /// <summary>
    /// Puts <paramref name="shown"/> in <paramref name="block"/>, in the field's
    /// font, at <paramref name="left"/> on the field's own line laid out at
    /// <paramref name="text"/>: the same size, centred where the field centres
    /// its text.
    /// </summary>
    private void PlaceAfterText(TextBlock block, string shown, double left, global::Windows.Foundation.Rect text, double height)
    {
        Typeset(block);
        block.Text = shown;
        Canvas.SetLeft(block, left);
        Canvas.SetTop(block, text.Y + (text.Height - height) / 2);
    }

    /// <summary>Has the empty field say what it searches, narrowed by the Scope shown as <paramref name="chip"/>; that is also its name to Narrator.</summary>
    private void ShowPlaceholder(ChosenScope? chip)
    {
        var placeholder = SearchField.Placeholder(chip);
        SearchBox.PlaceholderText = placeholder;
        AutomationProperties.SetName(SearchBox, placeholder);
    }

    /// <summary>The field's room changed, as when the chip or the button that empties it came or went: the answer and the Completion are measured again.</summary>
    private void ForgetWhatFitted()
    {
        _answerFitting.Forget();
        _completionFitting.Forget();
    }

    private void ShowCompletion()
    {
        // In a contrast theme only its grey would tell it from what was typed (rules C5 and C9).
        CompletionText.TextDecorations = _accessibility.HighContrast ? TextDecorations.Underline : TextDecorations.None;
        CompletionText.Visibility = Visibility.Visible;
        ShowTabHelp();
    }

    private void HideCompletion()
    {
        CompletionText.Visibility = Visibility.Collapsed;
        ShowTabHelp();
    }

    /// <summary>Has the field's help text, which Narrator reads, say what Tab would do: enter the Scope offered, or type the Completion drawn.</summary>
    private void ShowTabHelp()
    {
        var help = SearchField.TabHelp(SearchBox.Text, CompletionShown, _model.ScopeForTab?.Name);
        if (help != AutomationProperties.GetHelpText(SearchBox))
        {
            AutomationProperties.SetHelpText(SearchBox, help);
        }
    }

    private void HideAnswerInField()
    {
        InlineAnswerText.Visibility = Visibility.Collapsed;
        InlineNoteText.Visibility = Visibility.Collapsed;
        _placement = null;
    }

    /// <summary>The size of <paramref name="text"/> in <paramref name="block"/>'s font, the spaces at its end counted, as the field draws them.</summary>
    private static global::Windows.Foundation.Size Measured(TextBlock block, string text)
    {
        var width = MeasuredText.Width(text, part =>
        {
            block.Text = part;
            block.Measure(Unbounded);
            return block.DesiredSize.Width;
        });
        // The line's height, whatever its text: that of the last part measured.
        return new global::Windows.Foundation.Size(width, block.DesiredSize.Height);
    }

    /// <summary>
    /// Where the field lays out its text, in the answer's layer: its left edge,
    /// and the band its line is centred in, inside the field's padding.
    /// </summary>
    private global::Windows.Foundation.Rect TextArea()
    {
        // The field's text is held by the scroll viewer its template names
        // ContentElement, inside that viewer's padding.
        _textHolder ??= Descendant(SearchBox, "ContentElement") as ScrollViewer;
        Control holder = _textHolder is { } content ? content : SearchBox;
        var padding = holder.Padding;
        var border = holder == SearchBox ? SearchBox.BorderThickness : default;
        var origin = holder.TransformToVisual(AnswerLayer).TransformPoint(default);
        var scrolled = holder is ScrollViewer viewer ? viewer.HorizontalOffset : 0;
        return new global::Windows.Foundation.Rect(
            origin.X + border.Left + padding.Left - scrolled,
            origin.Y + border.Top + padding.Top,
            0,
            Math.Max(holder.ActualHeight - border.Top - border.Bottom - padding.Top - padding.Bottom, 0));
    }

    /// <summary>Gives <paramref name="block"/> the field's own font, so text in it is as wide as in the field.</summary>
    private void Typeset(TextBlock block)
    {
        block.FontFamily = SearchBox.FontFamily;
        block.FontSize = SearchBox.FontSize;
        block.FontWeight = SearchBox.FontWeight;
        block.FontStyle = SearchBox.FontStyle;
        block.FontStretch = SearchBox.FontStretch;
        block.CharacterSpacing = SearchBox.CharacterSpacing;
    }

    /// <summary>
    /// Where the field's room for an answer ends, from its left: before the
    /// button that empties it, whether or not that shows now. It shows only while
    /// the field has the keyboard, which the field may take after the answer is
    /// drawn, as when the panel is shown again with its Query kept (see
    /// <see cref="PanelLayout.AnswerRoomEnd"/>).
    /// </summary>
    private double AnswerRoomEnd()
    {
        var fieldRight = SearchBox.TransformToVisual(AnswerLayer)
            .TransformPoint(new global::Windows.Foundation.Point(SearchBox.ActualWidth - SearchBox.BorderThickness.Right, 0)).X;
        if (ClearButton() is not FrameworkElement clear)
        {
            return PanelLayout.AnswerRoomEnd(fieldRight, 0, null);
        }
        double? shownAt = clear is { Visibility: Visibility.Visible, ActualWidth: > 0 }
            ? clear.TransformToVisual(AnswerLayer).TransformPoint(default).X
            : null;
        var declared = Math.Max(double.IsFinite(clear.Width) ? clear.Width : 0, clear.MinWidth);
        var width = Math.Max(clear.ActualWidth, declared) + clear.Margin.Left + clear.Margin.Right;
        return PanelLayout.AnswerRoomEnd(fieldRight, width, shownAt);
    }

    /// <summary>
    /// The button the field's template has for emptying it, once the template is
    /// applied. As it shows or hides, the answer is measured again, so it is
    /// never drawn under it.
    /// </summary>
    private FrameworkElement? ClearButton()
    {
        if (_clearButton is null && Descendant(SearchBox, "DeleteButton") is FrameworkElement found)
        {
            _clearButton = found;
            found.SizeChanged += (_, _) =>
            {
                ForgetWhatFitted();
                Render();
            };
        }
        return _clearButton;
    }

    /// <summary>The element named <paramref name="name"/> inside <paramref name="root"/>'s template, if it has one.</summary>
    private static FrameworkElement? Descendant(DependencyObject root, string name)
    {
        for (var i = 0; i < VisualTreeHelper.GetChildrenCount(root); i++)
        {
            var child = VisualTreeHelper.GetChild(root, i);
            if (child is FrameworkElement { Name: var childName } element && childName == name)
            {
                return element;
            }
            if (Descendant(child, name) is FrameworkElement found)
            {
                return found;
            }
        }
        return null;
    }

    private void ListResults(bool inField)
    {
        if (!ReferenceEquals(_listedConfirming, _model.Confirming) || !ReferenceEquals(_listedFailure, _model.Failure) || _listedActions is not null)
        {
            // The selected row says something new: asking, or no longer asking, what failed, or back from the list.
            _announced = null;
        }
        _listed = _model.Results;
        _answerInField = inField;
        _listedConfirming = _model.Confirming;
        _listedFailure = _model.Failure;
        _listedActions = null;
        _selectedEntry = null;
        _selectedRow = null;
        _shortcutsShown = _model.ShowsRowShortcuts;
        ClearRows();
        // The answer drawn in the field has no row, and the rows are counted without it.
        var rows = InlineAnswer.Rows(_listed.Count, inField);
        for (var i = inField ? 1 : 0; i < _listed.Count; i++)
        {
            var row = Row(_listed[i], i, ResultText.RowPosition(i, inField), rows);
            _rows.Add(row);
            Rows.Children.Add(row.Root);
        }
        ShowListed();
    }

    /// <summary>Takes away the rows drawn, and what draws into them.</summary>
    private void ClearRows()
    {
        // Rows made anew, as while a Query is typed: the drop is put in place, never slid (ADR 0010).
        _listing++;
        HideDrop();
        _rows.Clear();
        _iconHosts.Clear();
        _thumbnailHosts.Clear();
        _shortcutLabels.Clear();
        Rows.Children.Clear();
    }

    /// <summary>
    /// Names the Correction the core searched for above the Results, or hides the
    /// line when there is none or the list Command-K opened is in their place;
    /// sizes the panel again when the line comes or goes. The core returns a
    /// Correction only with Results to show.
    /// </summary>
    private void DrawCorrection()
    {
        var correction = _model.ActionList is null ? _model.Correction : "";
        if (correction == CorrectionShown)
        {
            return;
        }
        CorrectionWord.Text = correction;
        CorrectionLine.Visibility = correction.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
        if (IsShown)
        {
            var place = Place();
            Resizing(() => SetClientSize(place.Width, place.Height));
        }
    }

    /// <summary>Shows the rows made, scrolled to the top, and sizes the panel for them.</summary>
    private void ShowListed()
    {
        var listed = Rows.Children.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        Separator.Visibility = listed;
        Scroller.Visibility = listed;
        Scroller.ChangeView(null, 0, null, disableAnimation: true);

        if (IsShown)
        {
            // Grows or shrinks downwards: the top stays where it is.
            var place = Place();
            Resizing(() => SetClientSize(place.Width, place.Height));
        }
    }

    /// <summary>
    /// Draws the list Ctrl+K opened in place of the rows: what can be done with the
    /// selected Result, each with its keys, or the apps Open with lists, the
    /// default marked. Its entries are selected and chosen as rows are.
    /// </summary>
    private void ListActions(ActionList list)
    {
        _listed = null;
        _listedActions = (list.Result, list.IsOpenWith);
        _selectedEntry = null;
        _selectedRow = null;
        _announcedEntry = null;
        ClearRows();
        for (var i = 0; i < list.Count; i++)
        {
            var row = EntryRow(list, i);
            _rows.Add(row);
            Rows.Children.Add(row.Root);
        }
        ShowListed();
    }

    /// <summary>Marks the selected entry of the list Ctrl+K opened, keeps it in view and reads it out to Narrator.</summary>
    private void ShowEntrySelection(ActionList list)
    {
        if (_selectedEntry == list.SelectedIndex)
        {
            return;
        }
        _selectedEntry = list.SelectedIndex;
        if (_selectedEntry is int selected && selected < _rows.Count)
        {
            Scroller.UpdateLayout();
            _rows[selected].Root.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
        }
        PlaceDrop(_selectedEntry is int entry && entry < _rows.Count ? entry : null);
        var spoken = list.IsOpenWith
            ? ResultText.SpokenApp(list.Apps[list.SelectedIndex], list.SelectedIndex, list.Count)
            : ResultText.SpokenAction(list.Actions[list.SelectedIndex], list.Result, list.SelectedIndex, list.Count, _model.ShowsPreview);
        if (IsShown && spoken != _announcedEntry)
        {
            _announcedEntry = spoken;
            Notify(spoken);
        }
    }

    /// <summary>Shows the rows' shortcuts while Ctrl alone is held, and hides them when it is let go.</summary>
    private void ShowRowShortcuts()
    {
        if (_shortcutsShown == _model.ShowsRowShortcuts)
        {
            return;
        }
        _shortcutsShown = _model.ShowsRowShortcuts;
        foreach (var label in _shortcutLabels)
        {
            label.Visibility = _shortcutsShown ? Visibility.Visible : Visibility.Collapsed;
        }
        // The shortcuts take the Key Hint's place on the Selected Result while Ctrl is held.
        if (_selectedRow is int selected)
        {
            RowOf(selected)?.Select(true);
        }
        ShowScopeHints();
    }

    /// <summary>Has the rows of the Scopes offered show their Key Hint again: the one Tab would enter has one, selected or not.</summary>
    private void ShowScopeHints()
    {
        for (var i = 0; i < _model.Results.Count; i++)
        {
            if (_model.Results[i].Kind == Kind.Scope)
            {
                RowOf(i)?.Select(i == _selectedRow);
            }
        }
    }

    /// <summary>How many rows show their shortcut now; for the pictures' and the self-check's checks.</summary>
    internal int RowShortcutsShown => _shortcutLabels.Count(label => label.Visibility == Visibility.Visible);

    /// <summary>The shortcuts the rows show now, in order; for the self-check's report.</summary>
    internal IReadOnlyList<string> RowShortcutLabels => _shortcutLabels.Where(label => label.Visibility == Visibility.Visible).Select(label => label.Text).ToArray();

    /// <summary>How many entries the list Ctrl+K opened draws; 0 while the Results are drawn.</summary>
    internal int EntriesShown => _listedActions is null ? 0 : _rows.Count;

    /// <summary>Marks the selected row, keeps it in view and tells Narrator about it; only the rows that change are touched.</summary>
    private void ShowSelection()
    {
        if (_selectedRow == _model.SelectedIndex)
        {
            return;
        }
        if (_selectedRow is int previous)
        {
            RowOf(previous)?.Select(false);
        }
        _selectedRow = _model.SelectedIndex;
        if (_selectedRow is int selected)
        {
            RowOf(selected)?.Select(true);
            BringSelectedIntoView();
        }
        ShowScopeHints();
        ShowTabHelp();
        PlaceDrop(_selectedRow is int row && ResultText.RowPosition(row, _answerInField) is var at && at >= 0 && at < _rows.Count ? at : null);
        // The answer in the field, selected, is drawn in the accent colour and underlined: Enter copies it.
        var answerSelected = _answerInField && _selectedRow == 0;
        if (answerSelected != _answerDrawnSelected)
        {
            _answerDrawnSelected = answerSelected;
            InlineAnswerText.Style = answerSelected ? _inlineAnswerSelectedStyle : _inlineAnswerStyle;
        }
        Announce();
    }

    /// <summary>
    /// Puts the drop behind row <paramref name="row"/> of those drawn, or hides it
    /// for none. It rests there by layout; when <see cref="SelectionDrop.Motion"/>
    /// says it slides, it sets off from where it is, at the speed it has on the way
    /// to another row, by a Translation that springs back to nothing while it
    /// stretches slightly and settles.
    /// </summary>
    private void PlaceDrop(int? row)
    {
        var motion = SelectionDrop.Motion(_dropRow, row, sameList: _dropListing == _listing, animationsOn: AnimationsOn);
        var (wasShown, fromTop) = (Drop.Visibility == Visibility.Visible, Drop.Margin.Top);
        (_dropRow, _dropListing) = (row, _listing);
        if (motion == DropMotion.Hidden || row is not int at)
        {
            HideDrop();
            return;
        }
        // Every row is given its height when it is made, and they are stacked with no space between them, so
        // where one is needs no layout: a row just made has none yet, nor has one while the panel is hidden.
        // The drop sits inside its row, as far from the rows beside it as from the Panel's sides.
        var top = _rows.Take(at).Sum(made => made.Root.Height) + PanelLayout.DropInset;
        var height = _rows[at].Root.Height - 2 * PanelLayout.DropInset;
        var (moving, passed) = (_dropMoving.Spring, Stopwatch.GetElapsedTime(_dropMoving.At).TotalSeconds);
        StopDrop();
        Drop.Margin = new Thickness(0, top, 0, 0);
        Drop.Height = height;
        Drop.Visibility = Visibility.Visible;
        if (motion == DropMotion.Slide && wasShown && fromTop != top)
        {
            var spring = moving.IsSettledAt(passed)
                ? new DropSpring(fromTop - top)
                : new DropSpring(fromTop - top + moving.OffsetAt(passed), moving.VelocityAt(passed));
            // Sent back as it set off, it has nowhere to go.
            if (!spring.IsSettledAt(0))
            {
                Slide(spring, height);
            }
        }
    }

    /// <summary>Has the drop slide back to where it rests by <paramref name="spring"/>, as on the Mac, stretching as it goes.</summary>
    private void Slide(DropSpring spring, double height)
    {
        _dropMoving = (spring, Stopwatch.GetTimestamp());
        // The compositor of the panel's root, which uses no Translation or Scale of its own.
        var compositor = ElementCompositionPreview.GetElementVisual(Root).Compositor;
        var linear = compositor.CreateLinearEasingFunction();
        var slide = compositor.CreateVector3KeyFrameAnimation();
        slide.Target = "Translation";
        var stretch = compositor.CreateVector3KeyFrameAnimation();
        stretch.Target = "Scale";
        var moments = spring.Moments();
        foreach (var moment in moments)
        {
            var progress = (float)(moment / moments[^1]);
            slide.InsertKeyFrame(progress, new Vector3(0, progress < 1 ? (float)spring.OffsetAt(moment) : 0, 0), linear);
            stretch.InsertKeyFrame(progress, new Vector3(1, progress < 1 ? (float)((height + spring.StretchAt(moment)) / height) : 1, 1), linear);
        }
        slide.Duration = stretch.Duration = TimeSpan.FromSeconds(moments[^1]);
        Drop.CenterPoint = new Vector3(0, (float)height / 2, 0);
        (_dropSlide, _dropStretch) = (slide, stretch);
        Drop.StartAnimation(slide);
        Drop.StartAnimation(stretch);
    }

    /// <summary>Stops the drop where it is meant to rest: no slide or stretch left.</summary>
    private void StopDrop()
    {
        if (_dropSlide is not null)
        {
            Drop.StopAnimation(_dropSlide);
        }
        if (_dropStretch is not null)
        {
            Drop.StopAnimation(_dropStretch);
        }
        (_dropSlide, _dropStretch) = (null, null);
        _dropMoving = default;
        Drop.Translation = Vector3.Zero;
        Drop.Scale = Vector3.One;
    }

    /// <summary>Hides the drop, with nothing selected or the rows made anew.</summary>
    private void HideDrop()
    {
        StopDrop();
        Drop.Visibility = Visibility.Collapsed;
        _dropRow = null;
    }

    /// <summary>Whether the drop is drawn, and behind which of the rows drawn; for the pictures' checks.</summary>
    internal int? DropRow => Drop.Visibility == Visibility.Visible ? _dropRow : null;

    /// <summary>The Key Hint the rows show now, the Selected Result's, or "" for none; for the pictures' checks.</summary>
    internal string KeyHintShown => _rows.Select(row => row.HintShown).FirstOrDefault(hint => hint.Length > 0) ?? "";

    /// <summary>The font the field and the rows are set in; for the pictures' report.</summary>
    internal string FontShown => SearchBox.FontFamily.Source;

    /// <summary>The row of the Result at <paramref name="index"/>; null for the answer drawn in the field.</summary>
    private RowView? RowOf(int index) =>
        ResultText.RowPosition(index, _answerInField) is var at && at >= 0 && at < _rows.Count ? _rows[at] : null;

    private void BringSelectedIntoView()
    {
        if (_selectedRow is int selected && RowOf(selected) is RowView row)
        {
            // A row just made has no place yet to scroll to.
            Scroller.UpdateLayout();
            row.Root.StartBringIntoView(new BringIntoViewOptions { AnimationDesired = false });
        }
    }

    /// <summary>
    /// Reads the newly selected Result out to Narrator, as the keyboard stays in
    /// the field; and the same one again when what is said of it changed, as when
    /// its Pick was forgotten and it is no longer offered to forget.
    /// </summary>
    private void Announce()
    {
        if (!IsShown || _model.SelectedIndex is not int index || _announced == _model.Results[index])
        {
            return;
        }
        _announced = _model.Results[index];
        Notify(ResultText.Saying(_announced, _model) is { } asking
            ? ResultText.SpokenAsking(asking)
            : ResultText.Announcement(_announced, index, _model.Results.Count, _answerInField, UserFolder));
    }

    /// <summary>Reads <paramref name="text"/> out to Narrator, as the keyboard stays in the field.</summary>
    private void Notify(string text)
    {
        var peer = FrameworkElementAutomationPeer.FromElement(SearchBox) ?? FrameworkElementAutomationPeer.CreatePeerForElement(SearchBox);
        peer?.RaiseNotificationEvent(
            AutomationNotificationKind.Other,
            AutomationNotificationProcessing.ImportantMostRecent,
            text,
            "Ferrolight.Selection");
    }

    /// <summary>
    /// One row, for the Result at <paramref name="index"/>, row <paramref name="position"/>
    /// of <paramref name="count"/>: its icon, its name (after its lead, if it has
    /// one) with the line under it, and its Key Hint while it is the Selected
    /// Result. Its Kind is read to Narrator but not drawn (ADR 0010).
    /// </summary>
    private RowView Row(Result result, int index, int position, int count)
    {
        // A Command asking before it runs says so in place of its name, and what Enter and Esc do under it; what failed, and why, the same.
        var asking = ResultText.Saying(result, _model);
        var failed = asking is not null && _model.Failure is not null;
        var icon = new Border
        {
            Width = Tokens.Panel.IconSide,
            Height = Tokens.Panel.IconSide,
            Child = failed ? new FontIcon { Style = _rowIconStyle, Glyph = Glyphs.Failure } : Icon(result),
        };
        AutomationProperties.SetAccessibilityView(icon, AccessibilityView.Raw);
        // A row that failed keeps its warning: no icon fetched later takes its place.
        if (!failed && IconKey.For(result, FoldersWithOwnIcons) is IconKey key)
        {
            if (!_iconHosts.TryGetValue(key, out var hosts))
            {
                _iconHosts[key] = hosts = [];
            }
            hosts.Add(icon);
        }
        else if (!failed && result.Entry is { HasPicture: true } entry)
        {
            if (!_thumbnailHosts.TryGetValue(entry.Id, out var hosts))
            {
                _thumbnailHosts[entry.Id] = hosts = [];
            }
            hosts.Add(icon);
        }
        var text = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        if (asking is not null)
        {
            text.Children.Add(new TextBlock { Style = _rowEmphasisNameStyle, Text = asking.Question });
            text.Children.Add(new TextBlock { Style = _rowSubtitleStyle, Text = asking.Hint });
        }
        else
        {
            text.Children.Add(RowTitle(result));
        }
        if (asking is null && ResultText.SubtitleParts(result, userFolder: UserFolder) is var (head, tail))
        {
            // Cut in its middle when too long, so a file's last folder stays in sight; Narrator reads the row's name, which holds it whole.
            text.Children.Add(new HeadTailLine
            {
                Children =
                {
                    new TextBlock { Style = _rowSubtitleStyle, Text = head },
                    new TextBlock { Style = _rowSubtitleStyle, Text = tail },
                },
            });
        }
        // Narrator reads the row's keys with its name, so the Key Hint itself is not read again.
        var hint = new TextBlock { Style = _keyHintStyle, Margin = new Thickness(Tokens.Panel.IconTextGap, 0, 0, 0) };
        AutomationProperties.SetAccessibilityView(hint, AccessibilityView.Raw);
        // Its shortcut, Ctrl+1 to Ctrl+9, shown while Ctrl alone is held, at the far right as a menu holds its keys:
        // a column of its own, at least as wide as the widest, so the shortcuts line up.
        var shortcut = new TextBlock
        {
            Style = _keyHintStyle,
            Text = RowShortcuts.Label(position) ?? "",
            Margin = new Thickness(Tokens.Panel.IconTextGap, 0, 0, 0),
            MinWidth = Tokens.Layout.ShortcutWidth,
            TextAlignment = TextAlignment.Right,
            Visibility = _shortcutsShown && RowShortcuts.Label(position) is not null ? Visibility.Visible : Visibility.Collapsed,
        };
        AutomationProperties.SetAccessibilityView(shortcut, AccessibilityView.Raw);
        if (RowShortcuts.Label(position) is not null)
        {
            _shortcutLabels.Add(shortcut);
        }
        var content = new Grid { Style = _rowContentStyle };
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(text, 1);
        Grid.SetColumn(hint, 2);
        Grid.SetColumn(shortcut, 3);
        content.Children.Add(icon);
        content.Children.Add(text);
        content.Children.Add(hint);
        content.Children.Add(shortcut);

        var root = new Grid { Style = _rowStyle, Height = PanelLayout.RowHeightAt(TextScale) };
        root.Children.Add(content);
        AutomationProperties.SetName(root, asking is not null
            ? ResultText.SpokenAsking(asking)
            : ResultText.Spoken(result, position, count, userFolder: UserFolder));
        root.PointerEntered += (_, _) => _model.Select(index);
        root.Tapped += (_, _) => _model.Activate(index);
        // What Ctrl+K lists for it is asked for only once it is selected, so typing makes no more work per row.
        return new RowView(root, hint, selected =>
            ReferenceEquals(_model.ScopeForTab, result) is var tabEnters && (selected || tabEnters)
                ? ResultText.RowKeyHint(result, _model.ActionsFor(result), selected, _shortcutsShown, asking is not null, tabEnters)
                : null);
    }

    /// <summary>
    /// One entry of the list Ctrl+K opened: an action, its glyph, its words and
    /// its keys at the right; or an app Open with lists, "Default" at the right of
    /// the one Windows opens the file with.
    /// </summary>
    private RowView EntryRow(ActionList list, int index)
    {
        string glyph, title, keys, spoken;
        if (list.IsOpenWith)
        {
            var app = list.Apps[index];
            (glyph, title, keys) = (Glyphs.OpenWithApp, app.Name, app.IsDefault ? "Default" : "");
            spoken = ResultText.SpokenApp(app, index, list.Count);
        }
        else
        {
            var action = list.Actions[index];
            (glyph, title, keys) = (Glyphs.For(action, list.Result), action.Title(list.Result, _model.ShowsPreview), action.Shortcut() ?? "");
            spoken = ResultText.SpokenAction(action, list.Result, index, list.Count, _model.ShowsPreview);
        }
        var icon = new Border { Width = Tokens.Panel.IconSide, Height = Tokens.Panel.IconSide, Child = new FontIcon { Style = _rowIconStyle, Glyph = glyph } };
        AutomationProperties.SetAccessibilityView(icon, AccessibilityView.Raw);
        var name = new TextBlock { Style = _rowNameStyle, Text = title, VerticalAlignment = VerticalAlignment.Center };
        var hint = new TextBlock { Style = _keyHintStyle, Text = keys, Margin = new Thickness(Tokens.Panel.IconTextGap, 0, 0, 0), Visibility = Visibility.Visible };
        AutomationProperties.SetAccessibilityView(hint, AccessibilityView.Raw);
        var content = new Grid { Style = _rowContentStyle };
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        content.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        Grid.SetColumn(name, 1);
        Grid.SetColumn(hint, 2);
        content.Children.Add(icon);
        content.Children.Add(name);
        content.Children.Add(hint);

        var root = new Grid { Style = _rowStyle, Height = PanelLayout.RowHeightAt(TextScale) };
        root.Children.Add(content);
        AutomationProperties.SetName(root, spoken);
        root.PointerEntered += (_, _) => _model.SelectEntry(index);
        root.Tapped += (_, _) => _model.ChooseEntry(index);
        // Its keys are always shown; the drop shows which entry is selected.
        return new RowView(root, null, _ => null);
    }

    /// <summary>
    /// The row's icon: an app's, a file's or a folder's once fetched, asking for
    /// it if not, and the Kind's glyph until then and for everything else.
    /// </summary>
    private UIElement Icon(Result result)
    {
        if (_icons is not null && IconKey.For(result, FoldersWithOwnIcons) is IconKey key)
        {
            var size = IconSize.For(_scale);
            if (_icons.TryGet(key, size, out var fetched))
            {
                if (fetched is not null)
                {
                    return Picture(new IconRequest(key, size), fetched);
                }
            }
            else
            {
                _icons.Request(key, size);
            }
        }
        else if (result.Entry is { HasPicture: true } entry && ReadClipboardEntry is not null)
        {
            var size = IconSize.For(_scale);
            if (_thumbnails.TryGet((entry.Id, size), out var thumbnail))
            {
                if (thumbnail is not null)
                {
                    return Thumbnail(thumbnail);
                }
            }
            else
            {
                LoadThumbnail(entry, size);
            }
        }
        else if (result.Entry is { Type: EntryType.Colour } named)
        {
            return Swatch(named.Colour, _swatchStyle);
        }
        return new FontIcon { Style = _rowIconStyle, Glyph = Glyphs.For(result) };
    }

    /// <summary>
    /// Makes a clipboard entry's own picture on a thread of its own, as icons are
    /// fetched, and draws it in the rows that show it once made, if they are
    /// still listed. One that cannot be made keeps the glyph.
    /// </summary>
    private void LoadThumbnail(ClipboardEntry entry, int size)
    {
        var entryId = entry.Id;
        // Asked once: until it is made, it is kept as not made.
        _thumbnails.Set((entryId, size), null);
        var read = ReadClipboardEntry!;
        s_clipboardPictures.Value.Run(() =>
        {
            IconImage? made = null;
            try
            {
                made = read(entryId) is { } copied ? PictureOf(copied, entry.Type, size) : null;
            }
            catch (Exception exception)
            {
                Log.Error($"a clipboard entry's picture could not be made: {exception.Message}");
            }
            if (made is null)
            {
                return;
            }
            DispatcherQueue.TryEnqueue(() =>
            {
                _thumbnails.Set((entryId, size), made);
                if (size == IconSize.For(_scale) && _thumbnailHosts.TryGetValue(entryId, out var hosts))
                {
                    foreach (var host in hosts)
                    {
                        host.Child = Thumbnail(made);
                    }
                }
            });
        });
    }

    /// <summary>
    /// The picture of a clipboard entry that has one: a copied image, an app's
    /// icon, or what File Explorer shows of an image file, asked for only when the
    /// core says it may be: not of a file on another computer or not downloaded.
    /// </summary>
    private static IconImage? PictureOf(Copied copied, EntryType type, int size)
    {
        if (copied is { ImageFormat: ImageFormat.Png, Image: byte[] png } && ImageCodec.Decode(png) is { } image)
        {
            var (width, height, bgra) = ClipboardImages.Thumbnail(image.Width, image.Height, image.Bgra, size);
            return new IconImage(bgra, width, height);
        }
        if (copied.Paths is not [var path])
        {
            return null;
        }
        if (type == EntryType.App)
        {
            return Icons.Load(IconKey.OwnIcon(path), size);
        }
        return Core.ReadPreview(path).Shows == PreviewShows.Picture && PreviewPictures.Make(path, size, size) is { } picture
            ? new IconImage(picture.Pixels, picture.Width, picture.Height)
            : null;
    }

    /// <summary>A square of the colour <paramref name="rgba"/> (0xRRGGBBAA), with an edge so that one like the panel's own is still seen.</summary>
    private static Border Swatch(uint rgba, Style style) => new()
    {
        Style = style,
        Background = Brush(rgba),
    };

    private static SolidColorBrush Brush(uint rgba) =>
        new(Windows.UI.Color.FromArgb((byte)rgba, (byte)(rgba >> 24), (byte)(rgba >> 16), (byte)(rgba >> 8)));

    /// <summary>A clipboard entry's own picture, drawn as an icon is.</summary>
    private Image Thumbnail(IconImage thumbnail)
    {
        return new Image { Source = Ui.Source(thumbnail), Width = IconSize.Points, Height = IconSize.Points, Stretch = Stretch.Uniform };
    }

    private Image Picture(IconRequest request, IconImage icon)
    {
        if (!_images.TryGet(request, out var source))
        {
            source = Ui.Source(icon);
            _images.Set(request, source);
        }
        return new Image { Source = source, Width = IconSize.Points, Height = IconSize.Points, Stretch = Stretch.Uniform };
    }

    /// <summary>An icon arrived, on the icon thread: draws it in the rows that show it, if they are still listed.</summary>
    private void OnIconLoaded(IconRequest request, IconImage? icon)
    {
        if (icon is null)
        {
            return;
        }
        DispatcherQueue.TryEnqueue(() =>
        {
            if (request.Size == IconSize.For(_scale) && _iconHosts.TryGetValue(request.Key, out var hosts))
            {
                foreach (var host in hosts)
                {
                    host.Child = Picture(request, icon);
                }
            }
            if (request == _previewIconRequest && PreviewIcon.Visibility == Visibility.Visible)
            {
                PreviewIcon.Child = PreviewIconImage(request, icon);
            }
        });
    }

    /// <summary>The row's name; after a lead, such as "Search the web for", the lead quiet and the name bold.</summary>
    private FrameworkElement RowTitle(Result result)
    {
        // An answer is what the person came for: bold, as on the Mac, and cut in its middle; a notice is neither.
        var isAnswer = result is { Kind: Kind.Answer, IsChoosable: true };
        if (result.Lead.Length == 0)
        {
            return isAnswer ? AnswerName(result.Name) : result.Words.Length > 0 ? NameWithWords(result) : new TextBlock { Style = _rowNameStyle, Text = result.Name };
        }
        var title = new Grid();
        title.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        title.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        var name = isAnswer ? AnswerName(result.Name) : new TextBlock { Style = _rowEmphasisNameStyle, Text = result.Name };
        Grid.SetColumn(name, 1);
        title.Children.Add(new TextBlock { Style = _rowLeadStyle, Text = result.Lead });
        title.Children.Add(name);
        return title;
    }

    /// <summary>A Quicklink's name, then the words typed for it, quiet: one line, so its end is cut when it is too long.</summary>
    private TextBlock NameWithWords(Result result)
    {
        var line = _nameWithWords.LoadContent().As<TextBlock>();
        line.Inlines[0].As<Run>().Text = result.Name;
        line.Inlines[1].As<Run>().Text = ResultText.Title(result)[result.Name.Length..];
        return line;
    }

    /// <summary>
    /// An answer's name, semibold and larger, and cut in its middle when too long for its row, as
    /// on the Mac, so its unit or ISO code stays in sight ("1,234,5…000.00 EUR").
    /// It is cut again whenever its room changes; Narrator reads the row's name,
    /// which holds it whole.
    /// </summary>
    private TextBlock AnswerName(string name)
    {
        var block = new TextBlock { Style = _rowAnswerStyle, Text = name };
        // Stretched across its column, it is as wide as its room whatever it says, so cutting it changes no size.
        block.SizeChanged += (_, args) =>
        {
            _measureName.Style = _rowAnswerStyle;
            var cut = MiddleCut.Cut(name, args.NewSize.Width, text => Measured(_measureName, text).Width);
            if (block.Text != cut)
            {
                block.Text = cut;
            }
            LastAnswerRowName = cut;
        };
        return block;
    }

    /// <summary>The name the last answer row laid out shows, cut or whole; for the screenshots' checks.</summary>
    internal string LastAnswerRowName { get; private set; } = "";

    /// <summary>How many listed rows draw a clipboard entry's own picture rather than its glyph; for the pictures' checks.</summary>
    internal int ThumbnailsShown => _thumbnailHosts.Values.Sum(hosts => hosts.Count(host => host.Child is Image));

    private void OnTextChanged(object sender, TextChangedEventArgs e)
    {
        // Raised after the text changed, also when Render set it; only a change the model has not seen is passed on.
        _field.TextChanged(SearchBox.Text);
    }

    // While an input method composes, the Completion is not drawn: what is typed is not settled yet.
    private void OnTextCompositionStarted(TextBox sender, TextCompositionStartedEventArgs args)
    {
        _composing = true;
        DrawCompletion();
    }

    private void OnTextCompositionEnded(TextBox sender, TextCompositionEndedEventArgs args)
    {
        _composing = false;
        DrawCompletion();
    }

    private void OnPreviewKeyDown(object sender, KeyRoutedEventArgs e)
    {
        _keysPressed++;
        TellKeyRead(e, "down");
        if (e.Key == VirtualKey.Delete)
        {
            LastDeleteKey = $"{HeldModifiers()} held, {(e.KeyStatus.WasKeyDown ? "a repeat" : "a first press")}{(_composing ? ", while composing" : "")}";
            if (e.KeyStatus.WasKeyDown)
            {
                DeleteRepeatsSeen++;
            }
        }
        // While an input method is composing, its keys are its own: Enter commits, the arrows choose.
        if (_composing)
        {
            return;
        }
        switch (e.Key)
        {
            case VirtualKey.Control or VirtualKey.LeftControl or VirtualKey.RightControl
                or VirtualKey.Shift or VirtualKey.LeftShift or VirtualKey.RightShift
                or VirtualKey.Menu or VirtualKey.LeftMenu or VirtualKey.RightMenu
                or VirtualKey.LeftWindows or VirtualKey.RightWindows:
                // The rows show their shortcuts while Ctrl alone is held; the key itself goes on to the field.
                _model.ShowsRowShortcuts = ActionKeys.ShowsRowShortcuts(HeldModifiers());
                return;
            case var digit when ActionKeys.RowNumber((int)digit, HeldModifiers()) is int number:
                // Ctrl and a digit opens that row, once however long it is held; with no such row the key does nothing.
                if (!e.KeyStatus.WasKeyDown)
                {
                    _model.ActivateRow(number, _answerInField);
                }
                break;
            case VirtualKey.P when ActionKeys.TogglesPreview((int)e.Key, HeldModifiers()):
                // Alt+P shows or hides the Preview, once however long it is held, whatever is selected.
                LastActionKey = $"Preview with {HeldModifiers()} held";
                if (!e.KeyStatus.WasKeyDown)
                {
                    _model.TogglePreview();
                }
                break;
            case VirtualKey.K when ActionKeys.OpensList((int)e.Key, HeldModifiers()):
                if (!e.KeyStatus.WasKeyDown)
                {
                    _model.ToggleActions();
                }
                break;
            case var key when ActionKeys.ActionFor((int)key, HeldModifiers()) is ResultAction action:
                // Ctrl+Enter, Ctrl+Shift+C and Ctrl+Shift+Enter: once, and never passed on to the field,
                // even on a Result without that action, where they do nothing.
                LastActionKey = $"{action} with {HeldModifiers()} held";
                if (!e.KeyStatus.WasKeyDown)
                {
                    _model.Perform(action);
                }
                break;
            case VirtualKey.Down or VirtualKey.Up when ActionKeys.ScrollsPreview((int)e.Key, HeldModifiers()) is bool down && ScrollPreview(down):
                // Alt+Down and Alt+Up scroll a text in the Preview, while there is more of it than is seen.
                break;
            case VirtualKey.Down:
                _model.SelectNext();
                break;
            case VirtualKey.Up:
                _model.SelectPrevious();
                break;
            case VirtualKey.Enter:
                // Alt+Enter pastes a clipboard entry keeping its formatting; for anything else it is Enter.
                LastEnterKey = $"{HeldModifiers()} held";
                _model.OpenSelection(keepFormatting: HeldModifiers() == Modifiers.Alt);
                break;
            case VirtualKey.P when HeldModifiers() == Modifiers.Control:
                // Pins or unpins the selected clipboard entry, once however long it is held; Ctrl+P does nothing in the field.
                if (!e.KeyStatus.WasKeyDown)
                {
                    _model.TogglePinSelection();
                }
                break;
            case VirtualKey.Delete when HeldModifiers() == Modifiers.Control && _model.Selected?.Entry is not null:
                // Deletes the selected clipboard entry, once however long it is held; on anything else, the field deletes a word.
                if (!e.KeyStatus.WasKeyDown)
                {
                    _model.DeleteSelection();
                }
                break;
            case VirtualKey.Z when HeldModifiers() == Modifiers.Control && UndoesDelete(e.KeyStatus.WasKeyDown):
                // With no delete to undo, the field undoes what was typed.
                break;
            case VirtualKey.Escape:
                _model.Cancel();
                break;
            case VirtualKey.Tab:
                // Tab, or Shift+Tab as on the Mac, enters the Scope offered, or else types the
                // Completion drawn after the caret, and only one that is drawn; either way the
                // keyboard stays in the field.
                if ((HeldModifiers() & ~Modifiers.Shift) == Modifiers.None && !_model.EnterScope() && CompletionShown.Length > 0)
                {
                    _model.AcceptCompletion();
                }
                break;
            case VirtualKey.Back when SearchBox.SelectionStart == 0 && SearchBox.SelectionLength == 0 && _model.Chip is not null:
                // At the start of the field, with nothing selected: leaves the Scope, putting back what was typed to enter it.
                _model.RemoveScope();
                break;
            case VirtualKey.Delete when ForgetKey.Read(HeldModifiers(), e.KeyStatus.WasKeyDown) is var press && press != ForgetPress.NotForget:
                // Forgets what learning did for the selected Result; on any other, the field has the key.
                // Held down, its repeats go nowhere: they would forget the next Item, or edit the field.
                if (press == ForgetPress.Forget && !_model.ForgetSelection())
                {
                    return;
                }
                break;
            default:
                return;
        }
        e.Handled = true;
    }

    /// <summary>Letting go of a modifier: the rows stop showing their shortcuts once Ctrl alone is no longer held.</summary>
    private void OnPreviewKeyUp(object sender, KeyRoutedEventArgs e)
    {
        TellKeyRead(e, "up");
        if (e.Key is VirtualKey.Control or VirtualKey.LeftControl or VirtualKey.RightControl
            or VirtualKey.Shift or VirtualKey.LeftShift or VirtualKey.RightShift
            or VirtualKey.Menu or VirtualKey.LeftMenu or VirtualKey.RightMenu
            or VirtualKey.LeftWindows or VirtualKey.RightWindows)
        {
            _model.ShowsRowShortcuts = ActionKeys.ShowsRowShortcuts(HeldModifiers());
        }
    }

    private void TellKeyRead(KeyRoutedEventArgs e, string how)
    {
        if (KeyRead is { } read)
        {
            read($"read {Keyboard.KeyName((int)e.Key)} {how}{(e.KeyStatus.WasKeyDown && how == "down" ? " (a repeat)" : "")}; held: {HeldModifiers()} to WinUI, "
                + $"{Keyboard.HeldForThisThread()} to this thread, {Keyboard.HeldNow()} to Windows{(_composing ? "; composing" : "")}");
        }
    }

    /// <summary>The modifier keys held as the key being handled was pressed.</summary>
    private static Modifiers HeldModifiers() =>
        (IsDown(VirtualKey.Control) ? Modifiers.Control : Modifiers.None)
        | (IsDown(VirtualKey.Shift) ? Modifiers.Shift : Modifiers.None)
        | (IsDown(VirtualKey.Menu) ? Modifiers.Alt : Modifiers.None)
        | (IsDown(VirtualKey.LeftWindows) || IsDown(VirtualKey.RightWindows) ? Modifiers.Windows : Modifiers.None);

    private static bool IsDown(VirtualKey key) =>
        InputKeyboardSource.GetKeyStateForCurrentThread(key).HasFlag(global::Windows.UI.Core.CoreVirtualKeyStates.Down);

    private void OnActivated(object sender, WindowActivatedEventArgs args)
    {
        if (args.WindowActivationState != WindowActivationState.Deactivated)
        {
            // The field can take the keyboard only once the window has it: asked for
            // as the window is shown, before WinUI has activated its contents, the
            // focus is lost, and what is typed reaches no control. Refused even now,
            // it is asked for again once the activation has been handled.
            if (!FocusSearchField())
            {
                DispatcherQueue.TryEnqueue(() => FocusSearchField());
            }
        }
        else if (HidesWhenDeactivated)
        {
            Hide(clickedAway: true);
        }
    }

    /// <summary>
    /// What decides where text drawn after the field's text goes, an answer or
    /// the Completion, and whether it fits: the field's text, what is drawn after
    /// it and any note at its right, the field's width and the text's size.
    /// </summary>
    private readonly record struct AfterTextKey(string Text, string Drawn, string Note, double FieldWidth, double TextScale, double RasterizationScale);

    /// <summary>Whether text drawn after the field's text fitted when it was last measured, and what for: measured again only when that changes.</summary>
    private sealed class Fitting
    {
        private AfterTextKey? _for;

        /// <summary>Whether it fitted when last measured.</summary>
        public bool Fits { get; private set; }

        /// <summary>Whether it was last measured for <paramref name="key"/>, so <see cref="Fits"/> holds for it.</summary>
        public bool Knows(AfterTextKey key) => _for == key;

        /// <summary>Keeps that it was measured for <paramref name="key"/>, and whether it <paramref name="fits"/>; returns that.</summary>
        public bool Keep(AfterTextKey key, bool fits)
        {
            _for = key;
            Fits = fits;
            return fits;
        }

        /// <summary>It is measured again next time.</summary>
        public void Forget() => _for = null;
    }

    /// <summary>Where the Completion was placed: after text ending at <see cref="TextEnd"/>, in a field whose room ends at <see cref="Right"/>.</summary>
    private readonly record struct CompletionMeasures(double TextEnd, double Width, double Right);

    /// <summary>Where the answer in the field was placed, from what was measured: kept as numbers, and put in words only when asked.</summary>
    private readonly record struct AnswerMeasures(
        global::Windows.Foundation.Rect Text, double QueryEnd, double Gap, double Width, double Height, double Right, double FieldWidth, double NoteWidth);

    /// <summary>
    /// A row as drawn, with its Key Hint: the words <paramref name="hintFor"/> gives
    /// for it, selected or not, or none. The drop behind it shows it is selected.
    /// </summary>
    private sealed class RowView(Grid root, TextBlock? hint, Func<bool, string?> hintFor)
    {
        public Grid Root { get; } = root;

        /// <summary>The Key Hint drawn now, or "" for none.</summary>
        public string HintShown => hint is { Visibility: Visibility.Visible } shown ? shown.Text : "";

        public void Select(bool selected)
        {
            if (hint is null)
            {
                return;
            }
            var words = hintFor(selected);
            hint.Text = words ?? "";
            hint.Visibility = words is null ? Visibility.Collapsed : Visibility.Visible;
        }
    }
}
