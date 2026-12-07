using Ferrolight.Boundary;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.Shell;

/// <summary>
/// What the panel shows and what its keys do: the Query, the Results the core
/// returned for it, and which Result is selected. As the Mac's SearchModel.
///
/// It decides nothing about the Results (ADR 0004): it passes the Query to the
/// core and keeps what comes back, in the order it comes back. Opening a Result
/// tells the core it was chosen for the Query, and the core learns from that.
/// Called on the thread that draws the panel.
/// </summary>
public sealed class SearchModel(CoreLibrary core, Action<Result> open, Action dismiss)
{
    /// <summary>The most Results asked of the core for one Query.</summary>
    public const int ResultLimit = 50;

    /// <summary>How long after the panel is hidden its Query is kept for when it is shown again.</summary>
    public static readonly TimeSpan KeepsQueryFor = TimeSpan.FromSeconds(60);

    private DateTimeOffset? _hiddenAt;

    /// <summary>Something the panel shows changed: the Query, the Results or the selection.</summary>
    public event Action? Changed;

    /// <summary>The Query typed so far.</summary>
    public string Query { get; private set; } = "";

    /// <summary>The core's Results for the Query, in its order.</summary>
    public IReadOnlyList<Result> Results { get; private set; } = [];

    /// <summary>The position of the selected Result in <see cref="Results"/>; null when there are none.</summary>
    public int? SelectedIndex { get; private set; }

    /// <summary>The selected Result, if any.</summary>
    public Result? Selected => SelectedIndex is int index ? Results[index] : null;

    /// <summary>The search field's text became <paramref name="query"/>: asks the core and selects the first Result.</summary>
    public void Edit(string query)
    {
        Query = query;
        Results = core.Search(Query, ResultLimit);
        SelectedIndex = Results.Count > 0 ? 0 : null;
        Changed?.Invoke();
    }

    /// <summary>
    /// Asks the core again for the same Query, as when the apps it holds changed,
    /// keeping the selected Result selected if it is still listed, and the first
    /// one selected otherwise.
    /// </summary>
    public void Refresh()
    {
        var selected = Selected;
        Results = core.Search(Query, ResultLimit);
        var kept = selected is null ? -1 : Results.ToList().FindIndex(selected.IsSame);
        SelectedIndex = kept >= 0 ? kept : Results.Count > 0 ? 0 : null;
        Changed?.Invoke();
    }

    /// <summary>The down arrow: selects the next Result, staying on the last.</summary>
    public void SelectNext()
    {
        if (SelectedIndex is int index)
        {
            SetSelection(Math.Min(index + 1, Results.Count - 1));
        }
    }

    /// <summary>The up arrow: selects the previous Result, staying on the first.</summary>
    public void SelectPrevious()
    {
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
    /// Enter: opens the selected Result and asks to be dismissed. An app, file,
    /// folder or settings page is first recorded with the core as chosen for the
    /// Query; the web search is not an Item, so nothing is learned from it. A
    /// Suggestion, a past Query, is put in the field as if typed.
    /// Kinds this interface does not handle yet are left alone: an answer, for
    /// one, is copied once Instant Answers come to Windows (#53).
    /// </summary>
    public void OpenSelection()
    {
        if (Selected is not Result result)
        {
            return;
        }
        switch (result.Kind)
        {
            case Kind.App or Kind.File or Kind.Folder or Kind.Settings:
                core.RecordPick(Query, result);
                open(result);
                dismiss();
                break;
            case Kind.WebSearch:
                open(result);
                dismiss();
                break;
            case Kind.Suggestion:
                // A past Query: put in the field as if typed, and the panel stays.
                Edit(result.Locator);
                break;
        }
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
    /// where it is, and asks the core again. For a Query, that is its Pick for the
    /// Query, and the Result stays selected wherever it now ranks; with nothing
    /// typed, it is everything learned about it, so it leaves the list and the one
    /// that took its place is selected. Returns false, doing nothing, when the
    /// selected Result is not forgettable.
    /// </summary>
    public bool ForgetSelection()
    {
        if (SelectedIndex is not int index || Selected is not { Forgettable: true } result)
        {
            return false;
        }
        core.Forget(Query, result);
        Results = core.Search(Query, ResultLimit);
        var kept = Results.ToList().FindIndex(result.IsSame);
        SelectedIndex = kept >= 0 ? kept : Results.Count > 0 ? Math.Min(index, Results.Count - 1) : null;
        Changed?.Invoke();
        return true;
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

    /// <summary>Esc: asks to be dismissed without opening anything.</summary>
    public void Cancel() => dismiss();

    /// <summary>The panel was hidden at <paramref name="time"/>.</summary>
    public void PanelHidden(DateTimeOffset time) => _hiddenAt = time;

    /// <summary>
    /// The panel is about to be shown at <paramref name="time"/>. Within
    /// <see cref="KeepsQueryFor"/> of being hidden the Query is kept, for the
    /// panel to select so typing replaces it; later, it is cleared. With nothing
    /// typed, the core is asked again, so the panel opens on what was opened most.
    /// </summary>
    public void PanelShowing(DateTimeOffset time)
    {
        if (Query.Length == 0 || _hiddenAt is DateTimeOffset hiddenAt && time - hiddenAt > KeepsQueryFor)
        {
            Edit("");
        }
        _hiddenAt = null;
    }

    private void SetSelection(int index)
    {
        if (SelectedIndex != index)
        {
            SelectedIndex = index;
            Changed?.Invoke();
        }
    }
}
