using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>Snippets through the wrapper (ADR 0021): found, changed in the settings file, and filled in.</summary>
public sealed class SnippetTests : IDisposable
{
    private static readonly Snippet Address = new("Größe", "12 Example Street\nKathmandu", "addr");
    private static readonly Filling Today = new("1 Jan 2027", "15:05", "2027-01-01");

    private readonly TempFolder _data = new("snippets");
    private readonly Core _core = new();

    public SnippetTests() => Assert.True(_core.SetDataDirectory(_data.Path));

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    [Fact]
    public void One_is_found_by_its_keyword_and_its_pick_is_recorded_by_its_name()
    {
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, Address));

        var row = _core.Search("addr", 10)[0];

        Assert.Equal((Kind.Snippet, "Größe", "Größe", "addr", "12 Example Street Kathmandu"), (row.Kind, row.Name, row.Locator, row.Keyword, row.Note));
        Assert.True(row.IsChoosable);
        Assert.True(_core.RecordPick("addr", row));
    }

    [Fact]
    public void They_are_added_changed_and_removed_in_the_order_of_their_names()
    {
        Assert.Empty(_core.Snippets());
        var thanks = new Snippet("Apology", "Sorry\r\nfor the wait");

        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, Address));
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, thanks));
        Assert.Equal([thanks with { Text = "Sorry\nfor the wait" }, Address], _core.Snippets());

        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet("Größe", Address with { Name = "Home", Keyword = "", Hotkey = "F9" }));
        Assert.Equal(Address with { Name = "Home", Keyword = "", Hotkey = "F9" }, _core.Snippets()[^1]);
        Assert.Equal("Home", _core.Pressed("F9")?.Name);

        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet("Home", null));
        Assert.Equal(["Apology"], _core.Snippets().Select(snippet => snippet.Name));
        Assert.Equal(SetSettingOutcome.Invalid, _core.ChangeSnippet("Home", null));
    }

    [Theory]
    [InlineData("", "text", "")]
    [InlineData("GRÖSSE", "", "")]
    [InlineData("größe", "text", "")]
    [InlineData("Other", "text", "g")]
    public void One_without_a_name_or_a_text_and_a_name_or_keyword_taken_are_refused_with_the_reason(string name, string text, string keyword)
    {
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, Address));

        Assert.Equal(SetSettingOutcome.Invalid, _core.ChangeSnippet(null, new Snippet(name, text, keyword)));

        Assert.False(string.IsNullOrEmpty(_core.SettingsRefusal));
        Assert.Equal([Address], _core.Snippets());
    }

    [Fact]
    public void It_is_filled_in_and_asks_for_the_clipboard_only_where_it_is_named()
    {
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, new Snippet("Log", "{isodate} {time} on {date}, {other}")));
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, new Snippet("Reply", "{date}: {clipboard}!")));

        Assert.Equal(new FilledSnippet("2027-01-01 15:05 on 1 Jan 2027, {other}", false), _core.FillSnippet("Log", Today));
        Assert.Equal(new FilledSnippet("1 Jan 2027: {clipboard}!", true), _core.FillSnippet("Reply", Today));
        Assert.Equal(new FilledSnippet("1 Jan 2027: über {date}!", true), _core.FillSnippet("Reply", Today with { Clipboard = "über {date}" }));
        Assert.Equal(new FilledSnippet("1 Jan 2027: !", true), _core.FillSnippet("Reply", Today with { Clipboard = "" }));
        Assert.Null(_core.FillSnippet("None", Today));
    }

    [Fact]
    public void Their_scope_says_how_to_add_one_while_there_are_none()
    {
        var found = _core.Find("/snippet ", 10);

        Assert.Equal("Snippets", found.Scope?.Label);
        var notice = Assert.Single(found.Results);
        Assert.Equal((Kind.Snippet, "No Snippets yet", "Add one in Settings", false), (notice.Kind, notice.Name, notice.Note, notice.IsChoosable));
    }

    [Fact]
    public void Its_words_for_a_log_leave_out_its_text() => Assert.DoesNotContain("Street", $"{Address}");

    [Fact]
    public void Without_a_data_folder_there_are_none_to_change()
    {
        using var core = new Core();

        Assert.Empty(core.Snippets());
        Assert.Equal(SetSettingOutcome.Failed, core.ChangeSnippet(null, Address));
    }
}
