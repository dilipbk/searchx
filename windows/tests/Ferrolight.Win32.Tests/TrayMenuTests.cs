using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// What the notification-area menu lists, in the Mac's order: showing the
/// Calculation History and the clipboard history first, then how the hotkey,
/// the file index and the clipboard history stand, then the settings and what
/// forgets, and quitting last.
/// </summary>
public class TrayMenuTests
{
    private static readonly ClipboardMenuState ClipboardOn = new(On: true, Paused: false, KeepDays: 30, Problem: null);

    private static TrayMenuState State(bool downloadExchangeRates = true, bool queryHistoryPaused = false, ClipboardMenuState? clipboard = null, bool setupDue = false) =>
        new("Alt+Space shows Ferrolight", () => "48,210 files indexed", downloadExchangeRates, queryHistoryPaused, clipboard ?? ClipboardOn, setupDue);

    /// <summary>Every line, those of submenus after their own, indented.</summary>
    private static IEnumerable<string> Lines(IReadOnlyList<TrayMenuItem> items, string indent = "") =>
        items.SelectMany(item => (string[])[
            indent + (item.IsSeparator ? "-" : item.Text),
            .. Lines(item.Children, indent + "  ")]);

    private static IEnumerable<TrayMenuItem> AllItems(IReadOnlyList<TrayMenuItem> items) =>
        items.SelectMany(item => (TrayMenuItem[])[item, .. AllItems(item.Children)]);

    [Fact]
    public void The_menu_lists_its_lines_in_the_Macs_order()
    {
        var lines = Lines(TrayIcon.MenuItems(State()));

        Assert.Equal(
            [
                "Show &calculation history",
                "&Show clipboard history",
                "-",
                "Alt+Space shows Ferrolight",
                "48,210 files indexed",
                "-",
                "&Download exchange rates",
                "C&lear calculation history",
                "&Pause query history",
                "Clear query &history",
                "-",
                "&Keep clipboard history",
                "Pa&use clipboard history",
                "Keep e&ntries for",
                "  &1 day",
                "  &7 days",
                "  &30 days",
                "  &90 days",
                "Clear clip&board history",
                "-",
                "&Forget what Ferrolight learned…",
                "-",
                "Se&ttings…",
                "Check for upd&ates…",
                "-",
                "&Quit Ferrolight",
            ],
            lines);
    }

    [Fact]
    public void The_lists_hotkeys_are_said_under_the_hotkey_while_there_are_any()
    {
        var lines = Lines(TrayIcon.MenuItems(State() with { ClipboardHotKeyLine = "Clipboard hotkey: Ctrl+Alt+V", WindowsHotKeyLine = "Open windows hotkey: Ctrl+Alt+W" })).ToList();

        Assert.Equal(["Alt+Space shows Ferrolight", "Clipboard hotkey: Ctrl+Alt+V", "Open windows hotkey: Ctrl+Alt+W", "48,210 files indexed"], lines.Skip(3).Take(4));
    }

    [Fact]
    public void While_first_run_setup_is_due_the_menu_offers_to_continue_it()
    {
        var lines = Lines(TrayIcon.MenuItems(State(setupDue: true))).ToList();

        Assert.Equal(["Se&ttings…", "Continue s&etup…", "Check for upd&ates…"], lines.SkipWhile(line => line != "Se&ttings…").Take(3));
        Assert.DoesNotContain("Continue s&etup…", Lines(TrayIcon.MenuItems(State())));
    }

    [Fact]
    public void Each_choice_is_listed_once_and_the_lines_saying_how_things_stand_choose_nothing()
    {
        var items = AllItems(TrayIcon.MenuItems(State(setupDue: true))).ToList();

        Assert.Equal(
            Enum.GetValues<TrayChoice>().Where(choice => choice != TrayChoice.None),
            items.Where(item => item.Choice != TrayChoice.None).Select(item => item.Choice).Order());
        Assert.Equal(
            ["Alt+Space shows Ferrolight", "48,210 files indexed"],
            items.Where(item => item.IsStatus).Select(item => item.Text));
    }

    [Fact]
    public void The_file_index_line_is_the_one_kept_current_while_the_menu_is_open()
    {
        Assert.Equal("48,210 files indexed", Assert.Single(TrayIcon.MenuItems(State()), item => item.IsIndexLine).Text);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Download_exchange_rates_is_ticked_while_the_download_is_on(bool on)
    {
        var items = TrayIcon.MenuItems(State(on));

        Assert.Equal(on, Assert.Single(items, item => item.Choice == TrayChoice.DownloadExchangeRates).Ticked);
        Assert.DoesNotContain(items, item => item.Ticked
            && item.Choice is not (TrayChoice.DownloadExchangeRates or TrayChoice.PauseQueryHistory or TrayChoice.KeepClipboardHistory));
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Pause_query_history_is_ticked_while_recording_queries_is_paused(bool paused)
    {
        var items = TrayIcon.MenuItems(State(queryHistoryPaused: paused));

        Assert.Equal(paused, Assert.Single(items, item => item.Choice == TrayChoice.PauseQueryHistory).Ticked);
    }

    [Fact]
    public void No_two_choices_in_one_menu_share_the_letter_that_chooses_them()
    {
        static void Check(IReadOnlyList<TrayMenuItem> items)
        {
            var letters = items
                .Where(item => item.Choice != TrayChoice.None || item.Children.Count > 0)
                .Select(item => char.ToLowerInvariant(item.Text[item.Text.IndexOf('&') + 1]))
                .ToList();
            Assert.Equal(letters.Count, letters.Distinct().Count());
            foreach (var item in items)
            {
                Check(item.Children);
            }
        }

        Check(TrayIcon.MenuItems(State()));
        Check(TrayIcon.MenuItems(State(setupDue: true)));
    }

    [Fact]
    public void Keep_clipboard_history_is_ticked_while_it_is_kept_and_pausing_and_clearing_need_it_kept()
    {
        var on = TrayIcon.MenuItems(State());
        var off = TrayIcon.MenuItems(State(clipboard: ClipboardOn with { On = false }));

        Assert.True(Assert.Single(on, item => item.Choice == TrayChoice.KeepClipboardHistory).Ticked);
        Assert.False(Assert.Single(off, item => item.Choice == TrayChoice.KeepClipboardHistory).Ticked);
        foreach (var choice in new[] { TrayChoice.PauseClipboardHistory, TrayChoice.ClearClipboardHistory })
        {
            Assert.True(Assert.Single(on, item => item.Choice == choice).Enabled);
            Assert.False(Assert.Single(off, item => item.Choice == choice).Enabled);
        }
        // How long entries are kept, and showing them, can be chosen either way.
        Assert.True(Assert.Single(off, item => item.Choice == TrayChoice.ShowClipboardHistory).Enabled);
        Assert.True(Assert.Single(off, item => item.Children.Count > 0).Enabled);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Pause_clipboard_history_is_ticked_while_recording_copies_is_paused(bool paused)
    {
        var items = TrayIcon.MenuItems(State(clipboard: ClipboardOn with { Paused = paused }));

        Assert.Equal(paused, Assert.Single(items, item => item.Choice == TrayChoice.PauseClipboardHistory).Ticked);
    }

    [Theory]
    [InlineData(1u, TrayChoice.KeepClipboardFor1Day)]
    [InlineData(7u, TrayChoice.KeepClipboardFor7Days)]
    [InlineData(30u, TrayChoice.KeepClipboardFor30Days)]
    [InlineData(90u, TrayChoice.KeepClipboardFor90Days)]
    public void The_days_entries_are_kept_for_are_ticked_and_each_choice_names_its_days(uint days, TrayChoice choice)
    {
        var keepFor = Assert.Single(TrayIcon.MenuItems(State(clipboard: ClipboardOn with { KeepDays = days })), item => item.Children.Count > 0);

        Assert.Equal(choice, Assert.Single(keepFor.Children, item => item.Ticked).Choice);
        Assert.Equal(days, TrayIcon.KeepDays(choice));
    }

    [Fact]
    public void Days_set_by_hand_to_another_number_tick_none()
    {
        var keepFor = Assert.Single(TrayIcon.MenuItems(State(clipboard: ClipboardOn with { KeepDays = 14 })), item => item.Children.Count > 0);

        Assert.DoesNotContain(keepFor.Children, item => item.Ticked);
        Assert.Null(TrayIcon.KeepDays(TrayChoice.Quit));
    }

    [Fact]
    public void A_clipboard_history_that_could_not_open_says_why_with_how_things_stand()
    {
        var items = TrayIcon.MenuItems(State(clipboard: ClipboardOn with { On = true, Problem = "Its key could not be read" }));

        Assert.Equal(
            ["Alt+Space shows Ferrolight", "48,210 files indexed", "Clipboard history is unavailable. Its key could not be read."],
            items.Where(item => item.IsStatus).Select(item => item.Text));
        Assert.False(Assert.Single(items, item => item.Choice == TrayChoice.PauseClipboardHistory).Enabled);
    }
}
