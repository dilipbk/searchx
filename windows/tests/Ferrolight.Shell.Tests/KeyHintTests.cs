using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The Key Hint at the right of the Selected Result (ADR 0010): what Enter does
/// to it, Ctrl+K when that lists more, and the key that forgets what learning
/// did, as on the Mac.
/// </summary>
public class KeyHintTests
{
    private static readonly Result Notepad = new("Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", Kind.App, Tier.ExactName);
    private static readonly Result Report = new("report.pdf", @"C:\Users\dilip\Documents\report.pdf", Kind.File, Tier.NamePrefix);
    private static readonly Result Taxes = new("Taxes", @"C:\Users\dilip\Documents\Taxes", Kind.Folder, Tier.NamePrefix);
    private static readonly Result Bluetooth = new("Bluetooth & devices", "ms-settings:bluetooth", Kind.Settings, Tier.NamePrefix);
    private static readonly Result Lock = new("Lock", "lock", Kind.Command, Tier.ExactName);
    private static readonly Result Answer = new("138", "120 + 15%", Kind.Answer, Tier.None, Note: "Exact");
    private static readonly Result Past = new("term", "term", Kind.Suggestion, Tier.None);
    private static readonly Result Web = new("rust tauri", "https://www.google.com/search?q=rust+tauri", Kind.WebSearch, Tier.None, Lead: "Search the web for", Note: "Google");

    private static string? Hint(Result result) => ResultText.KeyHint(result, ResultActions.For(result, app: null, powerShellCommand: null));

    [Fact]
    public void An_app_a_file_or_a_folder_opens_with_enter_and_lists_more_with_ctrl_k()
    {
        Assert.Equal("Enter Open · Ctrl+K Actions", Hint(Notepad));
        Assert.Equal("Enter Open · Ctrl+K Actions", Hint(Report));
        Assert.Equal("Enter Open · Ctrl+K Actions", Hint(Taxes));
    }

    [Fact]
    public void A_settings_page_and_a_command_list_their_keyword_or_hotkey_with_ctrl_k()
    {
        Assert.Equal("Enter Open · Ctrl+K Actions", Hint(Bluetooth));
        Assert.Equal("Enter Run · Ctrl+K Actions", Hint(Lock));
    }

    [Fact]
    public void An_instant_answer_says_enter_copies_it()
    {
        Assert.Equal("Enter Copy", Hint(Answer));
    }

    [Fact]
    public void A_result_whose_list_holds_only_what_enter_does_offers_no_ctrl_k()
    {
        Assert.Equal("Enter Use", Hint(Past));
        Assert.Equal("Enter Search", Hint(Web));
    }

    [Fact]
    public void A_quicklink_opens_and_one_that_waits_for_its_words_is_used()
    {
        var google = new Result("Google", "https://www.google.com/search?q=rust", Kind.Quicklink, Tier.None, Note: "google.com", Words: "rust");

        Assert.Equal("Enter Open · Ctrl+K Actions", Hint(google));
        Assert.Equal("Enter Use · Ctrl+K Actions", Hint(google with { Words = "", Fill = "g " }));
    }

    [Fact]
    public void A_snippet_is_pasted_with_enter()
    {
        Assert.Equal("Enter Paste · Ctrl+K Actions", Hint(new Result("Address", "Address", Kind.Snippet, Tier.ExactName, Note: "12 Example Street")));
        Assert.Null(Hint(new Result("No Snippets yet", "", Kind.Snippet, Tier.None, Note: "Add one in Settings", IsChoosable: false)));
    }

    [Fact]
    public void A_scope_offered_names_tab_also_while_a_result_under_it_is_selected()
    {
        var clipboard = new Result("Clipboard history", "/clipboard ", Kind.Scope, Tier.None);
        var actions = ResultActions.For(clipboard, app: null, powerShellCommand: null);

        Assert.Equal("Tab Search in it", ResultText.RowKeyHint(clipboard, actions, selected: true, shortcutsShown: false, asking: false));
        Assert.Equal("Tab Search in it", ResultText.RowKeyHint(clipboard, actions, selected: false, shortcutsShown: false, asking: false, tabEnters: true));
        // Another Scope is the one Tab enters, or the rows show their shortcuts.
        Assert.Null(ResultText.RowKeyHint(clipboard, actions, selected: false, shortcutsShown: false, asking: false));
        Assert.Null(ResultText.RowKeyHint(clipboard, actions, selected: false, shortcutsShown: true, asking: false, tabEnters: true));
    }

    [Fact]
    public void A_scope_offered_is_called_a_command_once_and_never_a_scope()
    {
        var clipboard = new Result("Clipboard history", "/clipboard ", Kind.Scope, Tier.None);

        Assert.Equal("Command", ResultText.Subtitle(clipboard));
        Assert.Equal("Clipboard history, Command, 1 of 3, Tab searches in it", ResultText.Spoken(clipboard, 0, 3));
    }

    [Fact]
    public void A_clipboard_entry_pastes_with_enter()
    {
        var entry = new Result("Invoice 42", "", Kind.Clipboard, Tier.None,
            Entry: new ClipboardEntry(1, DateTimeOffset.Now, "Notepad", ContentKind.Text, Pinned: false));
        Assert.Equal("Enter Paste · Ctrl+K Actions", Hint(entry));
    }

    [Fact]
    public void Ctrl_k_is_offered_exactly_when_its_list_holds_more_than_what_enter_does()
    {
        foreach (var result in new[] { Notepad, Report, Taxes, Bluetooth, Lock, Answer, Past, Web })
        {
            var actions = ResultActions.For(result, app: null, powerShellCommand: null);
            var hint = Hint(result)!;
            Assert.StartsWith("Enter ", hint);
            Assert.Equal(actions.Count > 1, hint.Contains("Ctrl+K Actions", StringComparison.Ordinal));
        }
    }

    [Fact]
    public void Where_learning_put_the_result_the_key_that_forgets_it_is_added()
    {
        Assert.Equal("Enter Open · Ctrl+K Actions · Ctrl+Shift+Delete Forget", Hint(Notepad with { Forgettable = true }));
        Assert.Equal("Enter Use · Ctrl+Shift+Delete Forget", Hint(Past with { Forgettable = true }));
    }

    [Fact]
    public void A_notice_that_cannot_be_chosen_has_no_key_hint()
    {
        var notice = new Result("Nothing copied yet", "", Kind.Clipboard, Tier.None, IsChoosable: false);
        Assert.Null(Hint(notice));
    }

    [Fact]
    public void Only_the_selected_row_shows_its_key_hint()
    {
        var actions = ResultActions.For(Notepad, app: null, powerShellCommand: null);
        Assert.Equal("Enter Open · Ctrl+K Actions", ResultText.RowKeyHint(Notepad, actions, selected: true, shortcutsShown: false, asking: false));
        Assert.Null(ResultText.RowKeyHint(Notepad, actions, selected: false, shortcutsShown: false, asking: false));
    }

    [Fact]
    public void No_key_hint_while_ctrl_is_held_or_a_command_asks_before_it_runs()
    {
        // Ctrl held shows Ctrl+1 to Ctrl+9 at the right instead; a Command asking says what Enter and Esc do under its question.
        var actions = ResultActions.For(Notepad, app: null, powerShellCommand: null);
        Assert.Null(ResultText.RowKeyHint(Notepad, actions, selected: true, shortcutsShown: true, asking: false));
        Assert.Null(ResultText.RowKeyHint(Lock, ResultActions.For(Lock, null, null), selected: true, shortcutsShown: false, asking: true));
    }
}
