namespace Ferrolight.Shell;

/// <summary>
/// What the measurement types into the panel, one per run, in turn: the Mac's
/// Queries, the same on both platforms so their numbers compare. On the Mac,
/// "saf" and "term" find apps (<see cref="SyntheticTree.AppQueries"/>); on
/// Windows "term" finds Terminal and "saf" finds whatever the PC has.
/// </summary>
public static class MeasureQueries
{
    public static readonly string[] All = ["report", "quarterly", "invoice 1", "saf", "budget plan", "notes", "term", "photo"];
}
