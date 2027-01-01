using Ferrolight.Boundary;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.Shell;

/// <summary>
/// What the panel shows and what its keys do: the Query, the Results the core
/// returned for it, and which Result is selected. As the Mac's SearchModel.
///
/// It decides nothing about the Results (ADR 0004): it passes the Query to the
/// core and keeps what comes back, in the order it comes back. Opening a Result
/// tells the core it was chosen for the Query, and the core learns from that;
/// choosing an answer hands its text to <paramref name="copy"/>, for the
/// clipboard, and once it is copied the core keeps the calculation; choosing a
/// clipboard entry hides the panel and hands the entry to <paramref name="paste"/>.
/// Called on the thread that draws the panel.
/// </summary>
/// <param name="core">The core asked for the Results and told what was chosen.</param>
/// <param name="open">Opens an app, file, folder, settings page or web search chosen.</param>
/// <param name="dismiss">Hides the panel.</param>
/// <param name="copy">Puts an answer's text on the clipboard; false if it could not, as when another app holds it.</param>
/// <param name="paste">
/// Pastes a clipboard entry into the app that was in front, once the panel is
/// hidden; true to keep its formatting (Alt+Enter).
/// </param>
/// <param name="actions">
/// What Windows is asked to do with a Result besides opening it: run a
/// Command, reveal, open with another app, run as administrator.
/// </param>
public sealed class SearchModel(
    CoreLibrary core, Action<Result> open, Action dismiss, Func<string, bool> copy, Action<ClipboardEntry, bool>? paste = null,
    SystemActions? actions = null)
{
    /// <summary>The most Results asked of the core for one Query.</summary>
    public const int ResultLimit = 50;

    /// <summary>The Query for which the core lists the Calculation History.</summary>
    public const string CalculationHistoryQuery = "=";

    /// <summary>The Query that narrows to the clipboard history, before anything is typed after it.</summary>
    public const string ClipboardHistoryQuery = "/clipboard ";

    /// <summary>The Query for which the core lists the open windows, before anything is typed after it.</summary>
    public const string OpenWindowsQuery = "/window ";

    /// <summary>What the core calls the Scope of the open windows.</summary>
    private const string OpenWindowsLabel = "Open windows";

    /// <summary>How long after the panel is hidden its Query is kept for when it is shown again.</summary>
    public static readonly TimeSpan KeepsQueryFor = TimeSpan.FromSeconds(60);

    private DateTimeOffset? _hiddenAt;

    /// <summary>Whether the core has the open windows only as they were before the panel was last shown.</summary>
    private bool _windowsAreDue;

    /// <summary>How many open windows were asked to close and have not answered.</summary>
    private int _closing;

    /// <summary>The open windows that answered that they are still open, in the order they were closed.</summary>
    private readonly List<Result> _stillOpen = [];

    /// <summary>Something the panel shows changed: the Query, the Results or the selection.</summary>
    public event Action? Changed;

    /// <summary>
    /// A Result was chosen and the core could not keep it: what it learned holds
    /// only until Ferrolight quits, and a calculation copied is not kept for
    /// <c>=</c>, most often because the data folder cannot be written.
    /// </summary>
    public event Action? NotSaved;

    /// <summary>
    /// <see cref="Failure"/> was set: the panel is shown again if it was hidden
    /// already, as before a Command is performed.
    /// </summary>
    public event Action? Failed;

    /// <summary>A hotkey pressed in any app has something to show in the panel, whether or not it is shown.</summary>
    public event Action? ShownByHotKey;

    /// <summary>
    /// The text given was copied: an answer, a path or a name, or the text of the
    /// Snippet of that name. Raised just before
    /// the panel is hidden, so a screen reader is told while it still has the
    /// keyboard (rulebook, E11).
    /// </summary>
    public event Action<string>? Copied;

    /// <summary>The open window of that title was closed from the panel, which a screen reader is told: its row only goes.</summary>
    public event Action<string>? WindowClosed;

    /// <summary>The Query typed so far, a Scope that narrows it included.</summary>
    public string Query { get; private set; } = "";

    /// <summary>
    /// The Completion of the Query: the text the core says would finish it as the
    /// first Result's name, drawn in grey after it; Tab types it. Empty when there
    /// is none.
    /// </summary>
    public string Completion { get; private set; } = "";

    /// <summary>
    /// The Correction the core searched for in place of the Query, drawn as
    /// "Showing results for" above the Results; the field keeps what was typed
    /// (ADR 0009). Empty when the Query was searched as typed.
    /// </summary>
    public string Correction { get; private set; } = "";

    /// <summary>The Scope the core says the Query is narrowed to, once a space ends the letters that name it; null while there is none.</summary>
    public ChosenScope? Scope { get; private set; }

    /// <summary>
    /// Whether the Scope is written out in the search field as typed instead of
    /// shown as its icon before the field: after the panel is shown again with the last Query
    /// selected, so typing replaces all of it, the Scope too. Any edit ends it.
    /// </summary>
    public bool ScopeIsWritten { get; private set; }

    /// <summary>The Scope shown as its icon before the search field, if any.</summary>
    public ChosenScope? Chip => ScopeIsWritten ? null : Scope;

    /// <summary>What was typed before the Scope was entered, which leaving it puts back; "" when it was not typed, as from the menu.</summary>
    private string _typedBeforeScope = "";

    /// <summary>The Result the core says to select at first.</summary>
    private int _firstSelected;

    /// <summary>What the search field holds: the Query after the Scope shown as a chip, or the whole Query when there is no chip.</summary>
    public string FieldText =>
        Chip is { } chip && Query.StartsWith(chip.Prefix, StringComparison.Ordinal) ? Query[chip.Prefix.Length..] : Query;

    /// <summary>The core's Results for the Query, in its order.</summary>
    public IReadOnlyList<Result> Results { get; private set; } = [];

    /// <summary>The position of the selected Result in <see cref="Results"/>; null when there are none.</summary>
    public int? SelectedIndex { get; private set; }

    /// <summary>The selected Result, if any.</summary>
    public Result? Selected => SelectedIndex is int index ? Results[index] : null;

    /// <summary>What Windows is asked to do with a Result besides opening it; the self-check swaps some for recorders.</summary>
    public SystemActions Actions { get; } = actions ?? new SystemActions();

    /// <summary>
    /// The Command asking before it runs, such as Restart: chosen once, it runs
    /// only if chosen again while still selected. Null while none is asking.
    /// </summary>
    public Result? Confirming { get; private set; }

    /// <summary>
    /// What could not be done with the selected Result, said on its row until
    /// something is typed, another is selected, it is chosen again or the panel is
    /// hidden; null while nothing failed.
    /// </summary>
    public ActionFailure? Failure { get; private set; }

    /// <summary>The Result last chosen, while it stays selected: the one a failure is about.</summary>
    private Result? _chosen;

    /// <summary>
    /// What an Item's hotkey shows in place of the Query's Results, until something
    /// is typed or the panel is shown anew: a Command asking before it runs, an Item
    /// that could not be opened, or a notice that names one that is gone.
    /// </summary>
    private Result? _shownAlone;

    /// <summary>Whether a hotkey shows something alone in place of the Query's Results.</summary>
    public bool ShowsAlone => _shownAlone is not null;

    /// <summary>The Result a hotkey opened last, which a failure told later is about.</summary>
    private Result? _openedByHotKey;

    /// <summary>
    /// What was asked to be done with the Result last chosen failed: said at once by
    /// what does it, the panel stays; said later, once the panel is hidden, as a
    /// Command does, <see cref="Failed"/> has the panel shown again. Nothing is said
    /// once that Result is no longer the selected one.
    /// </summary>
    public void Fail(ActionFailure failure)
    {
        if ((_chosen ?? _openedByHotKey) is not { } about)
        {
            return;
        }
        if (_chosen is null)
        {
            // Its row is not among the Results: it was opened from another app.
            ShowAlone(about);
            _chosen = about;
        }
        Failure = failure;
        Changed?.Invoke();
        Failed?.Invoke();
    }

    /// <summary>Does <paramref name="action"/> with <paramref name="result"/>; false if it failed at once.</summary>
    private bool Does(Result result, Action action)
    {
        _chosen = result;
        _openedByHotKey = null;
        Failure = null;
        action();
        return Failure is null;
    }

    /// <summary>Puts <paramref name="text"/>, of <paramref name="result"/>, on the clipboard; false if it could not.</summary>
    private bool Copies(Result result, string text) => Does(result, () =>
    {
        if (!copy(text))
        {
            Fail(ActionFailure.NotCopied(text));
        }
    });

    /// <summary>
    /// How many clipboard entries deleted can still be put back with Ctrl+Z, which
    /// the panel offers while there is one (rulebook, E12): until something is
    /// typed, the panel is hidden, or the panel says the time is up.
    /// </summary>
    public int DeletedToUndo { get; private set; }

    /// <summary>
    /// Ctrl+Z: puts back the clipboard entry deleted last, where it was, and selects
    /// it. False, doing nothing, when there is none, so the search field has the key.
    /// </summary>
    public bool UndoDelete()
    {
        if (DeletedToUndo == 0)
        {
            return false;
        }
        ActionList = null;
        var id = core.UndoDeleteClipboardEntry();
        DeletedToUndo = id == 0 ? 0 : DeletedToUndo - 1;
        Take(LookUp());
        var back = Results.ToList().FindIndex(result => result.Entry?.Id == id);
        SelectedIndex = back >= 0 ? back : FirstSelected();
        Changed?.Invoke();
        return true;
    }

    /// <summary>Ends the offer to undo a delete, and has the core forget what was deleted.</summary>
    public void ForgetDeleted()
    {
        if (DropDeleted())
        {
            Changed?.Invoke();
        }
    }

    private bool DropDeleted()
    {
        if (DeletedToUndo == 0)
        {
            return false;
        }
        DeletedToUndo = 0;
        core.ForgetDeletedClipboardEntries();
        return true;
    }

    private void ForgetFailure()
    {
        _chosen = null;
        Failure = null;
    }

    /// <summary>
    /// The list Ctrl+K opens in place of the Results, of what can be done with the
    /// selected Result; null while the Results are shown. The arrows, Enter and Esc
    /// work in it while it is open.
    /// </summary>
    public ActionList? ActionList { get; private set; }

    /// <summary>Whether the Preview is on: the core keeps it, also after a restart (ADR 0012).</summary>
    public bool ShowsPreview { get; private set; } = core.ShowsPreview;

    /// <summary>
    /// The Result the Preview is about while it is on: the one the list Ctrl+K
    /// opened is about, or else the selected one; null while it is off, and
    /// while nothing is selected, as with nothing typed: then its place stays
    /// empty. Whether it has a place at all is the panel's, which knows whether
    /// any Result is listed as a row.
    /// </summary>
    public Result? PreviewedResult => ShowsPreview ? ActionList?.Result ?? Selected : null;

    /// <summary>
    /// Alt+P, or its entry in the list Ctrl+K opens: shows the Preview or hides
    /// it, and has the core keep that. Closes the list.
    /// </summary>
    public void TogglePreview()
    {
        ActionList = null;
        core.ShowsPreview = !ShowsPreview;
        ShowsPreview = core.ShowsPreview;
        Changed?.Invoke();
    }

    /// <summary>
    /// The Tip the Preview shows next while nothing is selected (ADR 0013): the
    /// core keeps their order and words, and leaves out any about something off.
    /// </summary>
    /// <exception cref="InvalidOperationException">The core gave no Tip.</exception>
    public Tip NextTip() => core.NextTip();

    /// <summary>Whether the first nine rows show their shortcuts, Ctrl+1 to Ctrl+9: while Ctrl alone is held.</summary>
    public bool ShowsRowShortcuts
    {
        get;
        set
        {
            if (field != value)
            {
                field = value;
                Changed?.Invoke();
            }
        }
    }

    /// <summary>
    /// The Query became <paramref name="query"/>, Scope and all: asks the core and
    /// selects the Result it says to; with nothing typed, none. What names a Scope
    /// that has just become one is kept, for Backspace and Esc to put back.
    /// </summary>
    public void Edit(string query)
    {
        var before = Chip;
        Query = query;
        ScopeIsWritten = false;
        // Typing stops a Command asking, even if it stays selected, and goes back to the Results.
        Confirming = null;
        _shownAlone = null;
        _openedByHotKey = null;
        ForgetFailure();
        DropDeleted();
        ActionList = null;
        Take(LookUp());
        _typedBeforeScope = Scope is null ? "" : before is null ? Scope.Prefix.Trim() : _typedBeforeScope;
        SelectedIndex = FirstSelected();
        Changed?.Invoke();
    }

    /// <summary>
    /// The search field's text became <paramref name="text"/>: the Query becomes
    /// the Scope shown as a chip, if any, followed by it; or the text alone, a
    /// Scope written in it included, when there is no chip.
    /// </summary>
    public void EditField(string text) => Edit((Chip?.Prefix ?? "") + text);

    /// <summary>
    /// The Result Tab enters: the selected one if it is a Scope offered, or else
    /// the first Scope offered; null when none is, or while the list Ctrl+K opened
    /// is shown.
    /// </summary>
    public Result? ScopeForTab =>
        ActionList is not null ? null
        : Selected is { Kind: Kind.Scope } selected ? selected
        : Results.FirstOrDefault(result => result.Kind == Kind.Scope);

    /// <summary>Tab: searches only in the Scope offered. False, doing nothing, when none is.</summary>
    public bool EnterScope()
    {
        if (ScopeForTab is not { } offered)
        {
            return false;
        }
        Enter(offered);
        return true;
    }

    /// <summary>Narrows to the Scope <paramref name="offered"/>, keeping what was typed for Backspace and Esc to put back.</summary>
    private void Enter(Result offered)
    {
        var typed = Query;
        Edit(offered.Locator);
        _typedBeforeScope = typed;
    }

    /// <summary>
    /// Backspace at the start of the search field: leaves the Scope, putting back
    /// what was typed to enter it before the words typed since ("clip inv"). What
    /// began with "/" is put back only when there are no words, as it only named
    /// the Scope. False, doing nothing, when there is no chip.
    /// </summary>
    public bool RemoveScope()
    {
        if (Chip is null)
        {
            return false;
        }
        var (typed, words) = (_typedBeforeScope, FieldText);
        Edit(words.Length == 0 ? typed
            : typed.Length == 0 || typed[0] == '/' ? words
            : $"{typed} {words}");
        return true;
    }

    /// <summary>
    /// Tab: types the Completion, finishing the Query as the first Result's name.
    /// False, doing nothing, when there is no Completion.
    /// </summary>
    public bool AcceptCompletion()
    {
        if (Completion.Length == 0)
        {
            return false;
        }
        Edit(Query + Completion);
        return true;
    }

    /// <summary>
    /// Asks the core again for the same Query, as when the apps it holds changed,
    /// keeping the selected Result selected if it is still listed, and the one
    /// the core says to select otherwise.
    /// </summary>
    public void Refresh() => AskAgain();

    /// <summary>The down arrow: selects the next Result, staying on the last, or the first while none is selected; or, while the list Ctrl+K opened is shown, its next entry.</summary>
    public void SelectNext()
    {
        if (ActionList is { } list)
        {
            SelectEntry(list.SelectedIndex + 1);
            return;
        }
        if (SelectedIndex is int index)
        {
            SetSelection(Math.Min(index + 1, Results.Count - 1));
        }
        else if (Results.Count > 0)
        {
            SetSelection(0);
        }
    }

    /// <summary>The up arrow: selects the previous Result, staying on the first, and selecting none while none is selected; or, while the list Ctrl+K opened is shown, its previous entry.</summary>
    public void SelectPrevious()
    {
        if (ActionList is { } list)
        {
            SelectEntry(list.SelectedIndex - 1);
            return;
        }
        if (SelectedIndex is int index)
        {
            SetSelection(Math.Max(index - 1, 0));
        }
    }

    /// <summary>The pointer moved onto the row at <paramref name="index"/>: selects it, or the nearest end.</summary>
    public void Select(int index)
    {
        if (Results.Count > 0)
        {
            SetSelection(Math.Clamp(index, 0, Results.Count - 1));
        }
    }

    /// <summary>
    /// Enter, or Alt+Enter with <paramref name="keepFormatting"/>: opens the
    /// selected Result and asks to be dismissed. A clipboard entry is pasted once
    /// the panel is dismissed, into the app that was in front, rich text with its
    /// formatting only with Alt+Enter. An app, file,
    /// folder or settings page is first recorded with the core as chosen for the
    /// Query; the web search is not an Item, so nothing is learned from it. A
    /// Suggestion, a past Query, is put in the field as if typed. A Scope offered
    /// is entered, as Tab does, and nothing is learned from it. An answer is
    /// copied, and the core keeps the calculation, so <c>=</c> recalls it; if it
    /// could not be copied, nothing is kept and the panel stays. A notice, an
    /// answer with nothing to copy, does nothing. A Command is recorded as chosen,
    /// the panel is hidden, then it runs; one that asks first (Restart, Shut down
    /// and Empty Recycle Bin) only asks, and runs on the next Enter while it is
    /// still selected. A Snippet is filled in, the panel is hidden and it is pasted as a
    /// clipboard entry is, and recorded as chosen once it is on the clipboard; one that
    /// asks for copied text while there is none fails. An open window is brought to the
    /// front, and nothing is learned from it (ADR 0022). What fails at once keeps the panel, says so on its row
    /// (<see cref="Failure"/>) and is not recorded. While the list Ctrl+K opened is
    /// shown, chooses its selected entry instead.
    /// </summary>
    public void OpenSelection(bool keepFormatting = false)
    {
        if (ActionList is { } list)
        {
            ChooseEntry(list.SelectedIndex);
            return;
        }
        if (Selected is not { IsChoosable: true } result)
        {
            return;
        }
        switch (result.Kind)
        {
            case Kind.Clipboard when result.Entry is { } entry && paste is not null:
                // Hidden first, so the app it is pasted into is in front again.
                dismiss();
                paste(entry, keepFormatting);
                break;
            case Kind.Answer:
                if (!Copies(result, result.Copied))
                {
                    break;
                }
                // The Query it answers is its locator.
                ReportUnless(core.RecordCalculation(result.Locator, result.Copied));
                Copied?.Invoke(result.Copied);
                dismiss();
                break;
            case Kind.Quicklink when result.Fill.Length > 0:
                // It waits for its words: its Keyword is put in the field, and the panel stays.
                ReportUnless(core.RecordPick(Query, result));
                Edit(result.Fill);
                break;
            case Kind.App or Kind.File or Kind.Folder or Kind.Settings or Kind.Quicklink:
                if (Does(result, () => open(result)))
                {
                    ReportUnless(core.RecordPick(Query, result));
                    dismiss();
                }
                break;
            case Kind.Snippet:
                Does(result, () => PasteSnippet(result, Query));
                break;
            case Kind.Window:
                BringForward(result);
                break;
            case Kind.WebSearch:
                if (Does(result, () => open(result)))
                {
                    dismiss();
                }
                break;
            case Kind.Command when SystemCommands.From(result) is SystemCommand command:
                if (command.Confirmation() is not null && Confirming?.IsSame(result) != true)
                {
                    Confirming = result;
                    Changed?.Invoke();
                    break;
                }
                Confirming = null;
                ReportUnless(core.RecordPick(Query, result));
                // Hidden first, so the Command acts on the app the person was in.
                dismiss();
                Does(result, () => Actions.Run(command));
                break;
            case Kind.Suggestion:
                // A past Query: put in the field as if typed, and the panel stays.
                Edit(result.Locator);
                break;
            case Kind.Scope:
                Enter(result);
                break;
        }
    }

    /// <summary>
    /// The hotkey of the Item, Quicklink or Snippet <paramref name="result"/> was pressed in any
    /// app, and the core gave it (<c>Core.Pressed</c>): does what Enter does, counting
    /// it as a use but learning no Pick, as nothing was typed (ADR 0020). A running app
    /// is brought to the front instead of being started again, and minimised if it is in
    /// front, which is no use of it. A Quicklink that waits for its words is shown in the
    /// panel with its Keyword in the field, and so are a Command that asks first,
    /// asking, which only Enter then runs, and a notice that names an Item that is gone.
    /// A Snippet is pasted without the panel, which only shows what stopped it.
    /// </summary>
    public void Press(Result result)
    {
        ForgetFailure();
        _openedByHotKey = null;
        var command = SystemCommands.From(result);
        if (!result.IsChoosable || command?.Confirmation() is not null)
        {
            ShowAlone(result);
            Confirming = result.IsChoosable ? result : null;
            Changed?.Invoke();
            ShownByHotKey?.Invoke();
            return;
        }
        if (result.Fill.Length > 0)
        {
            ReportUnless(core.RecordPick("", result));
            _hiddenAt = null;
            Edit(result.Fill);
            ShownByHotKey?.Invoke();
            return;
        }
        if (result.Kind == Kind.Snippet)
        {
            _openedByHotKey = result;
            PasteSnippet(result, "");
            return;
        }
        if (command is SystemCommand runs)
        {
            _openedByHotKey = result;
            ReportUnless(core.RecordPick("", result));
            dismiss();
            Actions.Run(runs);
            return;
        }
        var did = result.Kind == Kind.App ? Actions.SwitchTo(result.Locator) : AppSwitch.NoWindow;
        if (did == AppSwitch.NoWindow)
        {
            _openedByHotKey = result;
            open(result);
            if (Failure is not null)
            {
                return;
            }
        }
        if (did != AppSwitch.Minimised)
        {
            ReportUnless(core.RecordPick("", result));
        }
        dismiss();
    }

    /// <summary>
    /// The Snippet <paramref name="snippet"/> as the Preview shows it: its date and time
    /// filled in and <c>{clipboard}</c> as written, as the clipboard is read only to
    /// paste (ADR 0021). Null when it is there no more.
    /// </summary>
    public string? SnippetText(Result snippet) =>
        core.FillSnippet(snippet.Locator, SnippetFilling.At(Actions.Now(), Actions.Culture()))?.Text;

    /// <summary>The Snippet <paramref name="snippet"/> filled in to paste or copy, with the clipboard's text only if it asks for it; null, saying why, when it cannot be.</summary>
    private string? FillIn(Result snippet)
    {
        var (now, culture) = (Actions.Now(), Actions.Culture());
        var filled = core.FillSnippet(snippet.Locator, SnippetFilling.At(now, culture));
        if (filled is { AsksForClipboard: true })
        {
            if (Actions.ClipboardText() is not { Length: > 0 } copied)
            {
                Fail(ActionFailure.NoClipboardText);
                return null;
            }
            filled = core.FillSnippet(snippet.Locator, SnippetFilling.At(now, culture, copied));
        }
        if (filled is null)
        {
            Fail(ActionFailure.NoSnippet(snippet.Name));
        }
        return filled?.Text;
    }

    /// <summary>Hides the panel and pastes <paramref name="snippet"/>, and records it as chosen for <paramref name="query"/> unless it could not be.</summary>
    private void PasteSnippet(Result snippet, string query)
    {
        if (FillIn(snippet) is not { } text)
        {
            return;
        }
        // Hidden first, so the app it is pasted into is in front again.
        dismiss();
        if (!Actions.PasteSnippet(text))
        {
            Fail(ActionFailure.NotPasted);
            return;
        }
        ReportUnless(core.RecordPick(query, snippet));
    }

    /// <summary>Shows <paramref name="result"/> alone in place of the Results, with nothing in the field.</summary>
    private void ShowAlone(Result result)
    {
        _hiddenAt = null;
        Edit("");
        _shownAlone = result;
        Take(LookUp());
        SelectedIndex = 0;
    }

    /// <summary>What the core finds for the Query, or what a hotkey shows in its place.</summary>
    private Found LookUp()
    {
        if (_shownAlone is { } alone)
        {
            return new Found([alone], "", null);
        }
        var found = core.Find(Query, ResultLimit);
        if (!_windowsAreDue || found.Scope?.Label != OpenWindowsLabel)
        {
            return found;
        }
        // Before they are listed, so that none moves once it is (rulebook, O9).
        ReadWindowsIfDue();
        return core.Find(Query, ResultLimit);
    }

    /// <summary>A click on the row at <paramref name="index"/>: selects it and opens it as Enter does.</summary>
    public void Activate(int index)
    {
        if (index >= 0 && index < Results.Count)
        {
            SetSelection(index);
            OpenSelection();
        }
    }

    /// <summary>
    /// Ctrl+Shift+Delete: forgets what was learned that put the selected Result
    /// where it is, and asks the core again. For an Item and a Query, that is its
    /// Pick for the Query, and the Result stays selected wherever it now ranks;
    /// with nothing typed, it is everything learned about the Item, and for a past
    /// Query offered as a Suggestion, that Query in the Query History: either way
    /// it leaves the list and the one that took its place is selected. Returns
    /// false, doing nothing, when the selected Result is not forgettable.
    /// </summary>
    public bool ForgetSelection()
    {
        if (SelectedIndex is not int index || Selected is not { Forgettable: true } result)
        {
            return false;
        }
        // False when there was nothing left to forget, as when the list was older
        // than what the core knows, or when it could not be saved: either way the
        // list is asked for again, to show what the core holds now.
        ActionList = null;
        core.Forget(Query, result);
        AskAgain(otherwise: index);
        return true;
    }

    /// <summary>
    /// Ctrl+P: pins the selected clipboard entry, or unpins it if it is pinned,
    /// and asks the core again; the entry stays selected wherever it now is,
    /// first among the pinned once pinned. False, doing nothing, when the
    /// selected Result is not a clipboard entry, so the search field has the key.
    /// </summary>
    public bool TogglePinSelection()
    {
        if (Selected?.Entry is not { } entry)
        {
            return false;
        }
        // False when the entry is gone or the history could not be written: either
        // way the list is asked for again, to show what the core holds now.
        ActionList = null;
        core.PinClipboardEntry(entry.Id, !entry.Pinned);
        Refresh();
        return true;
    }

    /// <summary>
    /// Ctrl+Delete: deletes the selected clipboard entry, with no question, as on
    /// the Mac, and asks the core again; the entry that took its place is
    /// selected, and <see cref="UndoDelete"/> puts it back. False, doing nothing, when the selected Result is not a
    /// clipboard entry, so the search field has the key, which deletes a word.
    /// </summary>
    public bool DeleteSelection()
    {
        if (SelectedIndex is not int index || Selected?.Entry is not { } entry)
        {
            return false;
        }
        ActionList = null;
        if (core.DeleteClipboardEntry(entry.Id))
        {
            DeletedToUndo++;
        }
        AskAgain(otherwise: index);
        return true;
    }

    /// <summary>
    /// "Show clipboard history" in the notification-area menu: narrows the Query
    /// to the clipboard history, so the core lists its entries, pinned first and
    /// the first selected, or says why there are none. Kept when the panel is
    /// then shown, however long it was hidden.
    /// </summary>
    public void ShowClipboardHistory()
    {
        _hiddenAt = null;
        Edit(ClipboardHistoryQuery);
        // Nothing was typed to enter it, so Esc closes the panel.
        _typedBeforeScope = "";
    }

    /// <summary>Whether the Query is narrowed to the clipboard history, so that its hotkey hides the panel rather than showing it.</summary>
    public bool ShowsClipboardHistory => Scope?.Label == "Clipboard history";

    /// <summary>Shows the open windows, as their hotkey does, the one before the current first and selected.</summary>
    public void ShowWindows()
    {
        _hiddenAt = null;
        _windowsAreDue = true;
        Edit(OpenWindowsQuery);
        // Nothing was typed to enter it, so Esc closes the panel.
        _typedBeforeScope = "";
    }

    /// <summary>Whether the Query is narrowed to the open windows, so that their hotkey hides the panel rather than showing it.</summary>
    public bool ShowsWindows => Scope?.Label == OpenWindowsLabel;

    /// <summary>
    /// Has the open windows read if they were not since the panel was shown. Their Scope reads
    /// them before it lists any; any other Query finds them from the next key on, as nothing
    /// listed for it moves while it is read (rulebook, O9).
    /// </summary>
    public void ReadWindowsIfDue()
    {
        if (_windowsAreDue)
        {
            _windowsAreDue = false;
            Actions.ReadWindows();
        }
    }

    /// <summary>Brings the open window <paramref name="window"/> to the front and hides the panel, or says on its row why it could not.</summary>
    private void BringForward(Result window)
    {
        if (Does(window, () =>
            {
                if (Actions.BringForward(window) is { } failure)
                {
                    Fail(failure);
                }
            }))
        {
            dismiss();
        }
    }

    /// <summary>
    /// The app of the open window <paramref name="window"/> was asked to close it, and it is
    /// <paramref name="closed"/>: its row goes and the one that took its place is selected, so that
    /// several can be closed in a row. If not, its app is asking something, most likely whether to
    /// save, so the window is brought to the front once every other one asked has answered too.
    /// Nothing if the panel is hidden or the window is not listed any more, as the person has gone
    /// on to something else.
    /// </summary>
    private void WindowAnswered(Result window, bool closed)
    {
        _closing--;
        if (_hiddenAt is null && IndexOf(window) is int index)
        {
            if (closed)
            {
                WindowClosed?.Invoke(window.Name);
                // It is not among them, so what takes its place is selected if it was.
                AskAgain(otherwise: index);
            }
            else if (!_stillOpen.Any(window.IsSame))
            {
                _stillOpen.Add(window);
            }
        }
        if (_closing > 0 || _stillOpen.Count == 0)
        {
            return;
        }
        Result[] asking = _stillOpen.Where(open => IndexOf(open) is not null).Reverse().ToArray();
        _stillOpen.Clear();
        BringAskingForward(asking);
    }

    /// <summary>Brings the windows <paramref name="asking"/> something to the front, so that the last of them ends there, and hides the panel.</summary>
    private void BringAskingForward(Result[] asking)
    {
        var failures = asking.Select(window => (Window: window, Failure: Actions.BringForward(window))).ToArray();
        if (failures.Any(tried => tried.Failure is null))
        {
            dismiss();
        }
        else if (failures.LastOrDefault(tried => tried.Failure != ActionFailure.WindowGone(tried.Window.Name)) is { Failure: { } failure } refused)
        {
            SelectedIndex = IndexOf(refused.Window);
            Does(refused.Window, () => Fail(failure));
        }
        else
        {
            // Closed after all, only slowly.
            Actions.ReadWindows();
            AskAgain();
        }
    }

    /// <summary>Where <paramref name="result"/> is among the Results; null if it is not.</summary>
    private int? IndexOf(Result result) => Results.ToList().FindIndex(result.IsSame) is var index and >= 0 ? index : null;

    /// <summary>Whether recording copies in the clipboard history is paused; false while it is off.</summary>
    public bool ClipboardPaused => core.ClipboardPaused;

    /// <summary>
    /// "Pause clipboard history": pauses recording copies, or takes it up again,
    /// and asks the core again, whose notice says so. False if no history is open
    /// or that could not be saved.
    /// </summary>
    public bool SetClipboardPaused(bool paused)
    {
        var changed = core.SetClipboardPaused(paused);
        Refresh();
        return changed;
    }

    /// <summary>"Clear clipboard history": deletes every entry that is not pinned, and asks the core again. False if no history is open or that could not be saved.</summary>
    public bool ClearClipboardHistory()
    {
        var cleared = core.ClearClipboard();
        Refresh();
        return cleared;
    }

    /// <summary>
    /// Forgets everything learned from what was chosen, so Results rank as on the
    /// first day, and asks the core again for the same Query. False if the core
    /// could not save that it forgot.
    /// </summary>
    public bool ForgetEverythingLearned()
    {
        var forgotten = core.ForgetLearned();
        Refresh();
        return forgotten;
    }

    /// <summary>
    /// "Show calculation history" in the notification-area menu: types <c>=</c>,
    /// so the core lists the calculations, newest first and the first selected,
    /// or says how they are kept while there are none. Kept when the panel is
    /// then shown, however long it was hidden.
    /// </summary>
    public void ShowCalculationHistory()
    {
        _hiddenAt = null;
        Edit(CalculationHistoryQuery);
    }

    /// <summary>"Clear calculation history": forgets every calculation kept, and asks the core again. False if that could not be saved.</summary>
    public bool ClearCalculationHistory()
    {
        var cleared = core.ClearCalculations();
        Refresh();
        return cleared;
    }

    /// <summary>Whether recording Queries in the Query History, which the core offers back as Suggestions, is paused.</summary>
    public bool QueryHistoryPaused => core.QueryHistoryPaused;

    /// <summary>"Pause query history": pauses recording Queries, or takes it up again. False if that could not be saved.</summary>
    public bool SetQueryHistoryPaused(bool paused) => core.SetQueryHistoryPaused(paused);

    /// <summary>"Clear query history": forgets every past Query, so none is suggested, and asks the core again. False if that could not be saved.</summary>
    public bool ClearQueryHistory()
    {
        var cleared = core.ClearQueryHistory();
        Refresh();
        return cleared;
    }

    /// <summary>
    /// Esc: while the list Ctrl+K opened shows the apps Open with offers, goes
    /// back to what can be done, Open with selected; while it shows that, closes
    /// it. While a Command is asking before it runs, stops it asking and keeps
    /// the panel, unless its hotkey showed the panel. While the Query is narrowed to a Scope, goes back to what was
    /// typed to enter it. Otherwise asks to be dismissed without opening anything.
    /// </summary>
    public void Cancel()
    {
        if (ActionList is { } list)
        {
            ActionList = list.IsOpenWith
                ? list with { IsOpenWith = false, SelectedIndex = Math.Max(0, IndexOf(list.Actions, ResultAction.OpenWith)) }
                : null;
            Changed?.Invoke();
            return;
        }
        // Shown over another app, which it goes back to.
        if (_shownAlone is not null)
        {
            dismiss();
            return;
        }
        if (Confirming is not null)
        {
            Confirming = null;
            Changed?.Invoke();
            return;
        }
        if (Chip is not null && _typedBeforeScope.Length > 0)
        {
            Edit(_typedBeforeScope);
            return;
        }
        dismiss();
    }

    /// <summary>
    /// The panel was hidden at <paramref name="time"/>. A Command asking before it
    /// runs stops asking, the list Ctrl+K opened closes, and the rows stop showing
    /// their shortcuts, as on the Mac.
    /// </summary>
    public void PanelHidden(DateTimeOffset time)
    {
        _hiddenAt = time;
        Confirming = null;
        Failure = null;
        DropDeleted();
        _stillOpen.Clear();
        ActionList = null;
        ShowsRowShortcuts = false;
    }

    /// <summary>
    /// Ctrl+K: opens the list of what can be done with the selected Result, in
    /// place of the Results, its first entry, what Enter does, selected; or closes
    /// the list if it is open. Open with is listed only when Windows offers an app
    /// to open the file with. A Command asking before it runs stops asking.
    /// Returns false, doing nothing, when nothing that can be chosen is selected.
    /// </summary>
    public bool ToggleActions()
    {
        if (ActionList is not null)
        {
            ActionList = null;
            Changed?.Invoke();
            return true;
        }
        if (MakeActionList() is not { } list)
        {
            return false;
        }
        Confirming = null;
        ActionList = list;
        Changed?.Invoke();
        return true;
    }

    /// <summary>The pointer moved onto the entry at <paramref name="index"/> of the list Ctrl+K opened: selects it, or the nearest end.</summary>
    public void SelectEntry(int index)
    {
        if (ActionList is not { Count: > 0 } list)
        {
            return;
        }
        var clamped = Math.Clamp(index, 0, list.Count - 1);
        if (clamped != list.SelectedIndex)
        {
            ActionList = list with { SelectedIndex = clamped };
            Changed?.Invoke();
        }
    }

    /// <summary>
    /// A click on the entry at <paramref name="index"/> of the list Ctrl+K opened,
    /// or Enter on the one selected: does that action with its Result, or opens
    /// the Result with that app. Does nothing for a position outside the list.
    /// </summary>
    public void ChooseEntry(int index)
    {
        if (ActionList is not { } list || index < 0 || index >= list.Count)
        {
            return;
        }
        if (list.IsOpenWith)
        {
            ActionList = null;
            if (Does(list.Result, () => Actions.OpenWith(list.Result.Locator, list.Apps[index])))
            {
                ReportUnless(core.RecordPick(Query, list.Result));
                dismiss();
            }
        }
        else
        {
            CarryOut(list.Actions[index], list);
        }
    }

    /// <summary>
    /// Does <paramref name="action"/> with the selected Result at once, as
    /// Ctrl+Enter, Ctrl+Shift+C and Ctrl+Shift+Enter do; with the list Ctrl+K
    /// opened shown, with the Result it is about. Open with shows the apps that
    /// can open it. Returns false, doing nothing, when the Result has no such action.
    /// </summary>
    public bool Perform(ResultAction action)
    {
        if ((ActionList ?? MakeActionList()) is not { } list || !list.Actions.Contains(action))
        {
            return false;
        }
        Confirming = null;
        CarryOut(action, list);
        return true;
    }

    /// <summary>
    /// Ctrl and the number <paramref name="number"/>: opens the Result on that row,
    /// as a click on it does, while the Results are shown; an answer drawn in the
    /// search field (<paramref name="firstIsInField"/>) has no row. False, doing
    /// nothing, when there is no such row or the list Ctrl+K opened is shown.
    /// </summary>
    public bool ActivateRow(int number, bool firstIsInField)
    {
        if (ActionList is not null || RowShortcuts.ResultIndex(number, Results.Count, firstIsInField) is not int index)
        {
            return false;
        }
        Activate(index);
        return true;
    }

    /// <summary>
    /// What can be done with <paramref name="result"/>, what Enter does first, as
    /// Ctrl+K lists it, for an app by what its entry in Start starts; what its
    /// Key Hint offers follows from it.
    /// </summary>
    public IReadOnlyList<ResultAction> ActionsFor(Result result) =>
        ResultActions.For(result, result.Kind == Kind.App ? Actions.AppFor(result.Locator) : null, Actions.PowerShellCommand);

    /// <summary>The list of what can be done with the selected Result, with the apps that can open it if any; null when nothing that can be chosen is selected.</summary>
    private ActionList? MakeActionList()
    {
        if (Selected is not { } result)
        {
            return null;
        }
        var listed = ActionsFor(result);
        if (listed.Count == 0)
        {
            return null;
        }
        IReadOnlyList<OpenWithApp> apps = [];
        if (listed.Contains(ResultAction.OpenWith))
        {
            apps = OpenWithApp.Ordered(Actions.AppsToOpen(result.Locator));
            if (apps.Count == 0)
            {
                listed = listed.Where(action => action != ResultAction.OpenWith).ToArray();
            }
        }
        return new ActionList(result, listed, apps);
    }

    /// <summary>
    /// Does <paramref name="action"/> with the Result <paramref name="list"/> is
    /// about, which is the selected one. Revealing, copying a path or a name,
    /// opening with another app and running as administrator each tell the core
    /// the Item was chosen for the Query, then ask to be dismissed; what fails at
    /// once keeps the panel and records nothing. Open with
    /// shows the apps the list holds in place of the actions.
    /// </summary>
    private void CarryOut(ResultAction action, ActionList list)
    {
        var result = list.Result;
        // The Results were asked for again under the list, and it is gone.
        if (Selected?.IsSame(result) != true)
        {
            ActionList = null;
            Changed?.Invoke();
            return;
        }
        var app = result.Kind == Kind.App ? Actions.AppFor(result.Locator) : null;
        switch (action)
        {
            case ResultAction.Choose:
                ActionList = null;
                Changed?.Invoke();
                OpenSelection();
                break;
            case ResultAction.RevealInExplorer when ResultActions.PathOf(result, app) is { } path:
                ActionList = null;
                if (Does(result, () => Actions.Reveal(path)))
                {
                    ReportUnless(core.RecordPick(Query, result));
                    dismiss();
                }
                break;
            case ResultAction.CopyPath or ResultAction.CopyName:
                var text = action == ResultAction.CopyName ? result.Name : ResultActions.PathOf(result, app);
                ActionList = null;
                if (text is null || !Copies(result, text))
                {
                    Changed?.Invoke();
                    break;
                }
                ReportUnless(core.RecordPick(Query, result));
                Copied?.Invoke(text);
                dismiss();
                break;
            case ResultAction.CopyText:
                ActionList = null;
                if (!Does(result, () =>
                    {
                        if (FillIn(result) is { } snippet && !copy(ClipboardWriting.WindowsLines(snippet)))
                        {
                            Fail(ActionFailure.NotCopied(result.Name));
                        }
                    }))
                {
                    break;
                }
                ReportUnless(core.RecordPick(Query, result));
                // Its name, as its text can be long, and is the person's own.
                Copied?.Invoke(result.Name);
                dismiss();
                break;
            case var _ when ResultActions.NotationOf(action) is { } notation && result.Entry is { } colour:
                var written = CoreLibrary.WriteColour(colour.Colour, notation);
                ActionList = null;
                if (!Copies(result, written))
                {
                    Changed?.Invoke();
                    break;
                }
                Copied?.Invoke(written);
                dismiss();
                break;
            case ResultAction.OpenWith:
                ActionList = list with { IsOpenWith = true, SelectedIndex = 0 };
                Changed?.Invoke();
                break;
            case ResultAction.RunAsAdministrator when RunAsAdministrator.Launch(result, app, Actions.PowerShellCommand) is { } launch:
                ActionList = null;
                if (Does(result, () => Actions.RunAsAdministrator(launch)))
                {
                    ReportUnless(core.RecordPick(Query, result));
                    dismiss();
                }
                break;
            case ResultAction.PasteWithFormatting:
                ActionList = null;
                OpenSelection(keepFormatting: true);
                break;
            case ResultAction.TogglePin:
                TogglePinSelection();
                break;
            case ResultAction.Delete:
                DeleteSelection();
                break;
            case ResultAction.TogglePreview:
                TogglePreview();
                break;
            case ResultAction.SaveAsSnippet when result.Entry is { } saved:
                ActionList = null;
                Does(result, () =>
                {
                    if (core.ClipboardEntry(saved.Id) is not { } entry)
                    {
                        Fail(ActionFailure.EntryNotSaved);
                        return;
                    }
                    dismiss();
                    Actions.SaveAsSnippet(entry.Text);
                });
                break;
            case ResultAction.CloseWindow:
                ActionList = null;
                ForgetFailure();
                Changed?.Invoke();
                _closing++;
                Actions.CloseWindow(result.WindowId, closed => WindowAnswered(result, closed));
                break;
            case ResultAction.MinimizeWindow:
                ActionList = null;
                ForgetFailure();
                Changed?.Invoke();
                Actions.MinimizeWindow(result.WindowId, Refresh);
                break;
            case ResultAction.SetKeys or ResultAction.EditInSettings:
                ActionList = null;
                dismiss();
                if (result.Kind == Kind.Quicklink)
                {
                    // Its Keyword and its hotkey are on its own form.
                    Actions.EditQuicklink(result.SavedAddress);
                }
                else if (result.Kind == Kind.Snippet)
                {
                    Actions.EditSnippet(result.Locator, action == ResultAction.SetKeys);
                }
                else
                {
                    Actions.SetKeys(result);
                }
                break;
        }
    }

    private static int IndexOf(IReadOnlyList<ResultAction> actions, ResultAction action)
    {
        for (var i = 0; i < actions.Count; i++)
        {
            if (actions[i] == action)
            {
                return i;
            }
        }
        return -1;
    }

    /// <summary>
    /// The panel is about to be shown at <paramref name="time"/>. Within
    /// <see cref="KeepsQueryFor"/> of being hidden the Query is kept, for the
    /// panel to select so typing replaces it, and the core is asked for it again;
    /// later, it is cleared. With nothing typed, the core is asked again, so the
    /// panel opens on what was opened most. A Scope kept with the Query is
    /// written out in the field, so selecting the field selects all of it; but
    /// not when the panel was not hidden first.
    /// </summary>
    public void PanelShowing(DateTimeOffset time)
    {
        // Turned on or off in the settings file while hidden, it is drawn as it now is.
        ShowsPreview = core.ShowsPreview;
        // Read already if its hotkey has just listed them.
        _windowsAreDue |= _hiddenAt is not null || !ShowsWindows;
        // Shown to say what failed, or by a hotkey, it is as it was, however long it was hidden.
        if (Failure is null && !(_shownAlone is not null && _hiddenAt is null) && (Query.Length == 0 || _hiddenAt is DateTimeOffset hiddenAt && time - hiddenAt > KeepsQueryFor))
        {
            Edit("");
        }
        else
        {
            // Shown again after being hidden: the Scope is written out, so selecting
            // the field selects all of it. Shown while it already is, as when
            // Ferrolight is started again, the field is left as it is, as on the Mac.
            if (_hiddenAt is not null)
            {
                ScopeIsWritten = Scope is not null;
            }
            // What was chosen before it was hidden changed what the core returns, as on the Mac.
            Refresh();
            if (_hiddenAt is not null && ShowsWindows && Failure is null)
            {
                // The first is the one before the current, whichever was chosen last time.
                SelectedIndex = FirstSelected();
                Changed?.Invoke();
            }
        }
        _hiddenAt = null;
    }

    /// <summary>
    /// Asks the core again for the same Query, keeping the selected Result selected
    /// wherever it now ranks; if it is gone, the one at <paramref name="otherwise"/>
    /// is selected, or the last if the list is now shorter. When none was
    /// selected, or <paramref name="otherwise"/> is null, the one the core says to
    /// select is, or none with nothing typed.
    /// </summary>
    private void AskAgain(int? otherwise = null)
    {
        var selected = Selected;
        Take(LookUp());
        var kept = selected is null ? -1 : Results.ToList().FindIndex(selected.IsSame);
        SelectedIndex = kept >= 0 ? kept
            : _shownAlone is not null ? 0
            : selected is null || otherwise is not int at ? FirstSelected()
            : Results.Count > 0 ? Math.Min(at, Results.Count - 1) : null;
        KeepConfirmationOnlyWhileSelected();
        Changed?.Invoke();
    }

    /// <summary>
    /// Keeps what the core <paramref name="found"/>: its Completion, Correction and Scope, and
    /// its Results unless they are the list already kept, Result for Result: then
    /// that list stays, so the panel, which makes its rows again only for a new
    /// list, does no work when nothing changed.
    /// </summary>
    private void Take(Found found)
    {
        Completion = found.Completion;
        Correction = found.Correction;
        Scope = found.Scope;
        _firstSelected = found.Selected;
        if (!found.Results.SequenceEqual(Results))
        {
            Results = found.Results;
        }
    }

    /// <summary>Raises <see cref="NotSaved"/> unless the core <paramref name="kept"/> what was chosen.</summary>
    private void ReportUnless(bool kept)
    {
        if (!kept)
        {
            NotSaved?.Invoke();
        }
    }

    /// <summary>
    /// What is selected when nothing was: the Result the core says to, or none with
    /// nothing typed, so a panel opened only to look has nothing chosen.
    /// </summary>
    private int? FirstSelected() => Results.Count > 0 && Query.Length > 0 ? _firstSelected : null;

    private void SetSelection(int index)
    {
        if (SelectedIndex != index)
        {
            SelectedIndex = index;
            KeepConfirmationOnlyWhileSelected();
            Changed?.Invoke();
        }
    }

    /// <summary>A Command asks, and a row says what failed, only while it is the selected Result: moving to another stops it.</summary>
    private void KeepConfirmationOnlyWhileSelected()
    {
        if (_chosen is { } chosen && Selected?.IsSame(chosen) != true)
        {
            ForgetFailure();
        }
        if (Confirming is { } asking && Selected?.IsSame(asking) != true)
        {
            Confirming = null;
        }
    }
}
