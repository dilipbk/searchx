using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// The Completion and the Scope that come with the Results, and the Query
/// History's own calls, read through the wrapper as the Mac's <c>Core.lookUp</c>
/// reads them.
/// </summary>
public sealed class ScopeTests : IDisposable
{
    private static readonly Item[] Apps =
    [
        new("Calculator", @"C:\Windows\System32\calc.exe"),
        new("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
        new("Café Menu", @"C:\Program Files\Café\café.exe"),
    ];

    private readonly Core _core = new();
    private readonly TempFolder _data = new("scope-tests");

    public ScopeTests()
    {
        Assert.True(_core.ReplaceItems(Kind.App, Apps));
        Assert.True(_core.SetDataDirectory(_data.Path));
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    [Fact]
    public void A_scope_ended_by_a_space_comes_with_its_label_and_the_text_that_names_it()
    {
        var found = _core.Find("/file report", 10);

        Assert.Equal(new ChosenScope("Files", "/file "), found.Scope);
    }

    [Fact]
    public void The_text_naming_a_scope_keeps_the_spaces_around_it()
    {
        var found = _core.Find("  /app  saf", 10);

        Assert.Equal(new ChosenScope("Apps", "  /app  "), found.Scope);
    }

    [Fact]
    public void The_words_after_a_scope_may_go_beyond_ASCII()
    {
        var found = _core.Find("/app café", 10);

        Assert.Equal(new ChosenScope("Apps", "/app "), found.Scope);
        Assert.Equal("Café Menu", found.Results[0].Name);
    }

    [Theory]
    [InlineData("/file")]
    [InlineData("fil")]
    public void Letters_that_choose_a_scope_offer_it_first_and_narrow_nothing(string query)
    {
        var found = _core.Find(query, 10);

        Assert.Null(found.Scope);
        Assert.Equal(("Files", "/file ", Kind.Scope), (found.Results[0].Name, found.Results[0].Locator, found.Results[0].Kind));
        Assert.Equal(new ChosenScope("Files", "/file "), _core.Find(found.Results[0].Locator, 10).Scope);
    }

    [Fact]
    public void The_first_result_that_fits_is_the_one_to_select_past_the_scope_offered()
    {
        Assert.Equal(0, _core.Find("clip", 10).Selected);

        Assert.True(_core.ReplaceItems(Kind.App, [.. Apps, new Item("Clipchamp", @"C:\Clipchamp.exe")]));
        var found = _core.Find("clip", 10);

        Assert.Equal((1, "Clipchamp"), (found.Selected, found.Results[found.Selected].Name));
    }

    [Theory]
    [InlineData("/")]
    [InlineData("/usr/local")]
    [InlineData("calc")]
    [InlineData("")]
    public void A_path_several_scopes_or_none_come_with_no_scope(string query)
    {
        Assert.Null(_core.Find(query, 10).Scope);
    }

    [Fact]
    public void Find_gives_the_same_results_as_search()
    {
        Assert.Equal(_core.Search("ca", 10), _core.Find("ca", 10).Results);
    }

    [Fact]
    public void A_query_whose_first_result_was_chosen_before_comes_with_its_completion()
    {
        Assert.Equal("", _core.Find("ter", 10).Completion);
        var terminal = _core.Search("term", 10).First(r => r.Name == "Terminal");
        Assert.True(_core.RecordPick("term", terminal));

        Assert.Equal("minal", _core.Find("ter", 10).Completion);
        Assert.Equal("minal", _core.Find("/app ter", 10).Completion);
        Assert.Equal("", _core.Find("ter ", 10).Completion);
    }

    [Fact]
    public void A_typo_comes_with_the_correction_it_was_searched_for_as()
    {
        var found = _core.Find("calcualtor", 10);

        Assert.Equal("calculator", found.Correction);
        Assert.Equal("Calculator", found.Results[0].Name);
        Assert.Equal("", _core.Find("calc", 10).Correction);
    }

    [Fact]
    public void The_query_history_can_be_paused_and_cleared()
    {
        var terminal = _core.Search("term", 10).First(r => r.Name == "Terminal");
        Assert.True(_core.RecordPick("term", terminal));
        Assert.Contains(_core.Search("te", 10), r => r.Kind == Kind.Suggestion && r.Name == "term");

        Assert.False(_core.QueryHistoryPaused);
        Assert.True(_core.SetQueryHistoryPaused(true));
        Assert.True(_core.QueryHistoryPaused);
        var calculator = _core.Search("calcu", 10).First(r => r.Name == "Calculator");
        Assert.True(_core.RecordPick("calcu", calculator));
        Assert.DoesNotContain(_core.Search("cal", 10), r => r.Kind == Kind.Suggestion);

        Assert.True(_core.ClearQueryHistory());
        Assert.DoesNotContain(_core.Search("te", 10), r => r.Kind == Kind.Suggestion);
        Assert.True(_core.SetQueryHistoryPaused(false));
        Assert.False(_core.QueryHistoryPaused);
    }
}
