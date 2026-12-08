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
/// clipboard, and once it is copied the core keeps the calculation.
/// Called on the thread that draws the panel.
/// </summary>
/// <param name="core">The core asked for the Results and told what was chosen.</param>
/// <param name="open">Opens an app, file, folder, settings page or web search chosen.</param>
/// <param name="dismiss">Hides the panel.</param>
/// <param name="copy">Puts an answer's text on the clipboard; false if it could not, as when another app holds it.</param>
public sealed class SearchModel(CoreLibrary core, Action<Result> open, Action dismiss, Func<string, bool> copy)
{
    /// <summary>The most Results asked of the core for one Query.</summary>
    public const int ResultLimit = 50;

    /// <summary>The Query for which the core lists the Calculation History.</summary>
    public const string CalculationHistoryQuery = "=";

    /// <summary>How long after the panel is hidden its Query is kept for when it is shown again.</summary>
    public static readonly TimeSpan KeepsQueryFor = TimeSpan.FromSeconds(60);

    private DateTimeOffset? _hiddenAt;

    /// <summary>Something the panel shows changed: the Query, the Results or the selection.</summary>
    public event Action? Changed;

    /// <summary>
    /// A Result was chosen and the core could not keep it: what it learned holds
    /// only until Ferrolight quits, and a calculation copied is not kept for
    /// <c>=</c>, most often because the data folder cannot be written.
    /// </summary>
    public event Action? NotSaved;

    /// <summary>
    /// An answer was chosen and could not be put on the clipboard, most often
    /// because another app holds it: the panel stays and the calculation is not
    /// kept, so the person can try again.
    /// </summary>
    public event Action? NotCopied;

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
        Take(core.Search(Query, ResultLimit));
        SelectedIndex = Results.Count > 0 ? 0 : null;
        Changed?.Invoke();
    }

    /// <summary>
    /// Asks the core again for the same Query, as when the apps it holds changed,
    /// keeping the selected Result selected if it is still listed, and the first
    /// one selected otherwise.
    /// </summary>
    public void Refresh() => AskAgain(otherwise: 0);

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
    /// Suggestion, a past Query, is put in the field as if typed. An answer is
    /// copied, and the core keeps the calculation, so <c>=</c> recalls it; if it
    /// could not be copied, nothing is kept and the panel stays. A notice, an
    /// answer with nothing to copy, does nothing.
    /// Kinds this interface does not handle yet are left alone.
    /// </summary>
    public void OpenSelection()
    {
        if (Selected is not { IsChoosable: true } result)
        {
            return;
        }
        switch (result.Kind)
        {
            case Kind.Answer:
                if (!copy(result.Copied))
                {
                    NotCopied?.Invoke();
                    break;
                }
                // The Query it answers is its locator.
                ReportUnless(core.RecordCalculation(result.Locator, result.Copied));
                dismiss();
                break;
            case Kind.App or Kind.File or Kind.Folder or Kind.Settings:
                ReportUnless(core.RecordPick(Query, result));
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
        core.Forget(Query, result);
        AskAgain(otherwise: index);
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

    /// <summary>Esc: asks to be dismissed without opening anything.</summary>
    public void Cancel() => dismiss();

    /// <summary>The panel was hidden at <paramref name="time"/>.</summary>
    public void PanelHidden(DateTimeOffset time) => _hiddenAt = time;

    /// <summary>
    /// The panel is about to be shown at <paramref name="time"/>. Within
    /// <see cref="KeepsQueryFor"/> of being hidden the Query is kept, for the
    /// panel to select so typing replaces it, and the core is asked for it again;
    /// later, it is cleared. With nothing typed, the core is asked again, so the
    /// panel opens on what was opened most.
    /// </summary>
    public void PanelShowing(DateTimeOffset time)
    {
        if (Query.Length == 0 || _hiddenAt is DateTimeOffset hiddenAt && time - hiddenAt > KeepsQueryFor)
        {
            Edit("");
        }
        else
        {
            // What was chosen before it was hidden changed what the core returns, as on the Mac.
            Refresh();
        }
        _hiddenAt = null;
    }

    /// <summary>
    /// Asks the core again for the same Query, keeping the selected Result selected
    /// wherever it now ranks; if it is gone, the one at <paramref name="otherwise"/>
    /// is selected, or the last if the list is now shorter.
    /// </summary>
    private void AskAgain(int otherwise)
    {
        var selected = Selected;
        Take(core.Search(Query, ResultLimit));
        var kept = selected is null ? -1 : Results.ToList().FindIndex(selected.IsSame);
        SelectedIndex = kept >= 0 ? kept : Results.Count > 0 ? Math.Min(otherwise, Results.Count - 1) : null;
        Changed?.Invoke();
    }

    /// <summary>
    /// Keeps <paramref name="found"/> as the Results, unless it is the list already
    /// kept, Result for Result: then that list stays, so the panel, which makes its
    /// rows again only for a new list, does no work when nothing changed.
    /// </summary>
    private void Take(IReadOnlyList<Result> found)
    {
        if (!found.SequenceEqual(Results))
        {
            Results = found;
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

    private void SetSelection(int index)
    {
        if (SelectedIndex != index)
        {
            SelectedIndex = index;
            Changed?.Invoke();
        }
    }
}
