using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The Correction the core searched for in place of a typo, kept for the line
/// above the Results, over a real core, as the Mac's SearchModelTests for
/// Correction (ADR 0009).
/// </summary>
public sealed class CorrectionTests : IDisposable
{
    private readonly Boundary.Core _core = new();
    private readonly TempFolder _data = new("correction");
    private readonly List<Result> _opened = [];
    private readonly SearchModel _model;

    public CorrectionTests()
    {
        _core.ReplaceItems(Kind.App,
        [
            new Item("Calculator", @"C:\Windows\System32\calc.exe"),
            new Item("Calculator Plus", @"C:\Program Files\Calculator Plus\calcplus.exe"),
            new Item("Paint", @"C:\Windows\System32\mspaint.exe"),
        ]);
        Assert.True(_core.SetDataDirectory(_data.Path));
        _model = new SearchModel(_core, _opened.Add, () => { }, _ => true);
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    [Fact]
    public void A_typo_shows_the_results_of_the_correction_the_core_searched_for()
    {
        _model.Edit("calcualtor");

        Assert.Equal("calculator", _model.Correction);
        Assert.Equal("calcualtor", _model.Query);
        Assert.Equal(["Calculator", "Calculator Plus"], _model.Results.Select(r => r.Name));
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void The_keys_move_over_the_results_under_the_correction_alone()
    {
        _model.Edit("calcualtor");

        _model.SelectNext();
        Assert.Equal(1, _model.SelectedIndex);
        _model.SelectPrevious();
        _model.SelectPrevious();
        Assert.Equal(0, _model.SelectedIndex);
        Assert.False(_model.AcceptCompletion());
        _model.OpenSelection();

        Assert.Equal(["Calculator"], _opened.Select(r => r.Name));
    }

    [Fact]
    public void A_query_found_as_typed_has_no_correction()
    {
        _model.Edit("calcualtor");
        Assert.Equal("calculator", _model.Correction);

        _model.Edit("calc");

        Assert.Equal("", _model.Correction);
    }
}
