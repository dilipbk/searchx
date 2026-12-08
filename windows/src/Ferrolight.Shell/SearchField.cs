namespace Ferrolight.Shell;

/// <summary>What drawing the model does to the search field's text.</summary>
public enum FieldDraw
{
    /// <summary>The field holds the Query: nothing to do.</summary>
    Agrees,

    /// <summary>The field holds typing the model has not seen yet: the model is told it, and the field kept.</summary>
    TellModel,

    /// <summary>The model changed its Query itself: the field is given it.</summary>
    ShowQuery,
}

/// <summary>
/// Keeps typing that the model has not seen yet. A text field raises its change
/// a moment after its text changes. If the model is drawn in that moment, for
/// another reason such as new Results for the same Query, writing the model's
/// Query into the field would wipe what was just typed (#107).
/// </summary>
public static class SearchField
{
    /// <summary>
    /// Decides what drawing the model does to a field holding <paramref name="field"/>.
    /// The model's Query is <paramref name="query"/>. <paramref name="agreed"/> is the
    /// Query the field and the model last held together. A Query the model has
    /// not changed since then gives way to the field's text; a changed one is shown.
    /// </summary>
    public static FieldDraw Decide(string field, string query, string agreed) =>
        field == query ? FieldDraw.Agrees
        : query == agreed ? FieldDraw.TellModel
        : FieldDraw.ShowQuery;
}
