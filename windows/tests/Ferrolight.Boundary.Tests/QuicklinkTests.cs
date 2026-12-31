using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>Quicklinks through the wrapper (ADR 0019): found with their words, and changed in the settings file.</summary>
public sealed class QuicklinkTests : IDisposable
{
    private readonly TempFolder _data = new("quicklinks");

    public void Dispose() => _data.Dispose();

    [Fact]
    public void A_keyword_and_words_give_the_address_with_the_words_in_it()
    {
        using var core = new Core();

        var row = core.Search("g rust tauri", 10)[0];

        Assert.Equal(
            new Result("Google", "https://www.google.com/search?q=rust%20tauri", Kind.Quicklink, Tier.None, Note: "google.com", Words: "rust tauri",
                SavedAddress: "https://www.google.com/search?q={query}"),
            row);
        Assert.True(core.RecordPick("g rust tauri", row));
    }

    [Fact]
    public void Without_words_it_says_what_to_put_in_the_field()
    {
        using var core = new Core();

        var row = core.Search("google", 10)[0];

        Assert.Equal(("Google", "", "g ", "g · google.com"), (row.Name, row.Words, row.Fill, row.Note));
    }

    [Fact]
    public void They_are_added_changed_and_removed_in_the_settings()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        var before = core.Quicklinks();
        Assert.Equal(new Quicklink("Google", "g", "https://www.google.com/search?q={query}"), before[0]);
        var notes = new Quicklink("Größe", "größe", "https://notes.example/standup");

        Assert.Equal(SetSettingOutcome.Saved, core.ChangeQuicklink(null, notes));
        Assert.Equal(notes, core.Quicklinks()[^1]);
        Assert.Equal("https://notes.example/standup", core.Search("größe", 10)[0].Locator);

        Assert.Equal(SetSettingOutcome.Saved, core.ChangeQuicklink(notes.Address, notes with { Keyword = "" }));
        Assert.Equal("", core.Quicklinks()[^1].Keyword);

        Assert.Equal(SetSettingOutcome.Saved, core.ChangeQuicklink(notes.Address, null));
        Assert.Equal(before, core.Quicklinks());
        Assert.Equal(SetSettingOutcome.Invalid, core.ChangeQuicklink(notes.Address, null));
    }

    [Theory]
    [InlineData("Again", "g", "https://example.com/")]
    [InlineData("Calculator", "calc", @"C:\Windows\System32\calc.exe")]
    [InlineData("Calculator", "calc", @"\\server\share\calc.exe")]
    [InlineData("Calculator", "calc", "file:///C:/Windows/System32/calc.exe")]
    [InlineData("Words", "words", "search-ms:query={query}")]
    public void A_keyword_taken_and_an_address_that_may_not_be_opened_are_refused_with_the_reason(string name, string keyword, string address)
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        var before = core.Quicklinks();

        Assert.Equal(SetSettingOutcome.Invalid, core.ChangeQuicklink(null, new Quicklink(name, keyword, address)));

        Assert.False(string.IsNullOrEmpty(core.SettingsRefusal));
        Assert.Equal(before, core.Quicklinks());
    }

    [Fact]
    public void Without_a_data_folder_there_are_none_to_change()
    {
        using var core = new Core();

        Assert.Empty(core.Quicklinks());
        Assert.Equal(SetSettingOutcome.Failed, core.ChangeQuicklink(null, new Quicklink("Docs", "docs", "https://docs.example/")));
        Assert.Equal(SetSettingOutcome.Failed, core.ChangeQuicklink("https://docs.example/", null));
    }
}
