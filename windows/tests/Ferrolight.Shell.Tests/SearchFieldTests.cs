using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Whether the search field's text or the model's Query wins when the panel draws
/// the model: the field raises its change a moment after the text changes, so
/// the model can be drawn while it holds typing the model has not seen (#107).
/// </summary>
public class SearchFieldTests
{
    [Fact]
    public void A_field_holding_the_query_agrees()
    {
        Assert.Equal(FieldDraw.Agrees, SearchField.Decide(field: "blue", query: "blue", agreed: "blue"));
    }

    [Fact]
    public void Typing_the_model_has_not_seen_is_kept_and_passed_on_when_only_the_results_changed()
    {
        // The index changed and the model asked the core again, for the same Query, before the field said it was typed into.
        Assert.Equal(FieldDraw.TellModel, SearchField.Decide(field: "bluetooth", query: "", agreed: ""));
        Assert.Equal(FieldDraw.TellModel, SearchField.Decide(field: "blue", query: "blu", agreed: "blu"));
    }

    [Fact]
    public void A_query_the_model_changed_itself_is_shown()
    {
        // "Show calculation history" types = for the person; showing the panel later clears the Query.
        Assert.Equal(FieldDraw.ShowQuery, SearchField.Decide(field: "", query: "=", agreed: ""));
        Assert.Equal(FieldDraw.ShowQuery, SearchField.Decide(field: "network", query: "", agreed: "network"));
    }

    [Fact]
    public void When_both_changed_the_models_query_is_shown()
    {
        Assert.Equal(FieldDraw.ShowQuery, SearchField.Decide(field: "networ", query: "=", agreed: "netwo"));
    }

    [Fact]
    public void The_empty_field_says_what_is_searched()
    {
        // ADR 0010: the brand shows in the empty Panel only in the Heat caret and these words.
        Assert.Equal("Apps, files, answers…", SearchField.DefaultPlaceholder);
        Assert.Equal(SearchField.DefaultPlaceholder, SearchField.Placeholder(null));
    }

    [Theory]
    [InlineData("Files", "Search files")]
    [InlineData("Settings pages", "Search settings pages")]
    [InlineData("Clipboard history", "Search clipboard history")]
    public void The_empty_field_after_a_chip_says_what_the_scope_searches(string label, string placeholder)
    {
        Assert.Equal(placeholder, SearchField.Placeholder(new Boundary.ChosenScope(label, "/x ")));
    }

    [Fact]
    public void Narrator_is_told_a_chip_was_made_and_how_to_remove_it()
    {
        Assert.Equal("Narrowed to Files. Backspace at the start removes it",
            SearchField.ChipAnnouncement(new Boundary.ChosenScope("Files", "/file ")));
        Assert.Equal("No longer narrowed", SearchField.ChipRemovedAnnouncement);
    }

    [Fact]
    public void Narrator_is_told_when_a_chip_is_made_or_removed()
    {
        var files = new Boundary.ChosenScope("Files", "/file ");
        Assert.Equal(SearchField.ChipAnnouncement(files), SearchField.ChipChangeAnnouncement(before: null, now: files));
        Assert.Equal(SearchField.ChipRemovedAnnouncement, SearchField.ChipChangeAnnouncement(before: files, now: null));
        Assert.Null(SearchField.ChipChangeAnnouncement(before: null, now: null));
    }

    [Fact]
    public void Narrator_is_told_of_another_scope_replacing_the_chip()
    {
        var files = new Boundary.ChosenScope("Files", "/file ");
        var apps = new Boundary.ChosenScope("Apps", "/app ");
        Assert.Equal(SearchField.ChipAnnouncement(apps), SearchField.ChipChangeAnnouncement(before: files, now: apps));
    }

    [Fact]
    public void Narrator_is_not_told_again_when_only_the_spaces_around_the_scope_change()
    {
        // A space typed at the start of the field after the chip joins the text that names the Scope.
        var before = new Boundary.ChosenScope("Apps", "/app ");
        var now = new Boundary.ChosenScope("Apps", "/app  ");
        Assert.Null(SearchField.ChipChangeAnnouncement(before, now));
    }

    [Fact]
    public void The_fields_right_names_the_scope_once_words_are_typed_or_offers_to_undo_a_delete()
    {
        var clipboard = new Boundary.ChosenScope("Clipboard history", "/clipboard ");
        Assert.Equal("", SearchField.Note("", clipboard, deletedToUndo: 0));
        Assert.Equal("Clipboard history", SearchField.Note("inv", clipboard, deletedToUndo: 0));
        Assert.Equal("", SearchField.Note("inv", chip: null, deletedToUndo: 0));
        Assert.Equal("Deleted. Ctrl+Z to undo", SearchField.Note("inv", clipboard, deletedToUndo: 1));
        Assert.Equal("Deleted. Ctrl+Z to undo", SearchField.Note("", chip: null, deletedToUndo: 2));
    }

    [Fact]
    public void Narrator_can_read_what_Tab_would_complete_the_field_to()
    {
        Assert.Equal("Tab completes it to terminal", SearchField.TabHelp("ter", "minal", scope: null));
        Assert.Equal("", SearchField.TabHelp("ter", "", scope: null));
        // Tab enters a Scope offered before it types a Completion.
        Assert.Equal("Tab searches in Clipboard history", SearchField.TabHelp("clip", "board", "Clipboard history"));
    }
}
