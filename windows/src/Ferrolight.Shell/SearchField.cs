using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What drawing the model does to the search field's text.</summary>
public enum FieldDraw
{
    /// <summary>The field holds what the model has for it: nothing to do.</summary>
    Agrees,

    /// <summary>The field holds typing the model has not seen yet: the model is told it, and the field kept.</summary>
    TellModel,

    /// <summary>The model changed its Query itself, or made or removed a chip: the field is given its text.</summary>
    ShowQuery,
}

/// <summary>
/// Keeps typing that the model has not seen yet. A text field raises its change
/// a moment after its text changes. If the model is drawn in that moment, for
/// another reason such as new Results for the same Query, writing the model's
/// Query into the field would wipe what was just typed (#107). Also what the
/// field says while it is empty, and what Narrator is told about it.
/// </summary>
public static class SearchField
{
    /// <summary>What the empty field says with no chip before it (ADR 0010).</summary>
    public const string DefaultPlaceholder = "Apps, files, answers…";

    /// <summary>At the field's right after a clipboard entry was deleted, while it can be put back; Narrator is told the same.</summary>
    public const string UndoOffer = "Deleted. Ctrl+Z to undo";

    /// <summary>
    /// What is drawn at the field's right: the offer to undo while
    /// <paramref name="deletedToUndo"/> entries deleted can be put back; or else the
    /// name of the Scope shown as <paramref name="chip"/>, once words typed as
    /// <paramref name="text"/> hide the placeholder that says it. Empty for nothing.
    /// </summary>
    public static string Note(string text, ChosenScope? chip, int deletedToUndo) =>
        deletedToUndo > 0 ? UndoOffer : text.Length > 0 && chip is not null ? chip.Label : "";

    /// <summary>What Narrator is told when Backspace removes the chip.</summary>
    public const string ChipRemovedAnnouncement = "No longer narrowed";

    /// <summary>
    /// Decides what drawing the model does to a field holding <paramref name="field"/>.
    /// The model's text for the field is <paramref name="query"/>: its Query after
    /// any chip. <paramref name="agreed"/> is the text the field and the model last
    /// held together. Text the model has not changed since then gives way to the
    /// field's; changed text is shown.
    /// </summary>
    public static FieldDraw Decide(string field, string query, string agreed) =>
        field == query ? FieldDraw.Agrees
        : query == agreed ? FieldDraw.TellModel
        : FieldDraw.ShowQuery;

    /// <summary>What the empty field says: what is searched, narrowed by the Scope shown as <paramref name="chip"/>, as "Search files".</summary>
    public static string Placeholder(ChosenScope? chip) =>
        chip is null ? DefaultPlaceholder : "Search " + chip.Label.ToLowerInvariant();

    /// <summary>What Narrator is told when <paramref name="chip"/> is made: what is searched now, and how to search everything again.</summary>
    public static string ChipAnnouncement(ChosenScope chip) => $"Narrowed to {chip.Label}. Backspace at the start removes it";

    /// <summary>
    /// What Narrator is told as the chip changes from <paramref name="before"/>
    /// to <paramref name="now"/>: that one was made, or removed; null when the
    /// same Scope is still shown, also when only the spaces typed around its name
    /// changed.
    /// </summary>
    public static string? ChipChangeAnnouncement(ChosenScope? before, ChosenScope? now) =>
        now?.Label == before?.Label ? null
        : now is not null ? ChipAnnouncement(now)
        : ChipRemovedAnnouncement;

    /// <summary>
    /// What Narrator can read about the field: what Tab would do. It enters
    /// <paramref name="scope"/>, the name of the Scope offered, if any; or types
    /// <paramref name="completion"/> while that is drawn after
    /// <paramref name="text"/>. Empty with neither.
    /// </summary>
    public static string TabHelp(string text, string completion, string? scope) =>
        scope is not null ? $"Tab searches in {scope}"
        : completion.Length == 0 ? "" : $"Tab completes it to {text}{completion}";
}
