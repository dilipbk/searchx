using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// What the notification-area menu lists, in the Mac's order: showing the
/// Calculation History first, then how the hotkey and the file index stand,
/// then the settings and what forgets, and quitting last.
/// </summary>
public class TrayMenuTests
{
    private static TrayMenuState State(bool downloadExchangeRates = true, bool queryHistoryPaused = false) =>
        new("Alt+Space shows Ferrolight", () => "48,210 files indexed", downloadExchangeRates, queryHistoryPaused);

    [Fact]
    public void The_menu_lists_its_lines_in_the_Macs_order()
    {
        var lines = TrayIcon.MenuItems(State()).Select(item => item.IsSeparator ? "-" : item.Text);

        Assert.Equal(
            [
                "Show &calculation history",
                "-",
                "Alt+Space shows Ferrolight",
                "48,210 files indexed",
                "-",
                "&Download exchange rates",
                "C&lear calculation history",
                "&Pause query history",
                "Clear query &history",
                "&Forget what Ferrolight learned…",
                "-",
                "&Quit Ferrolight",
            ],
            lines);
    }

    [Fact]
    public void Each_choice_is_listed_once_and_the_lines_saying_how_things_stand_choose_nothing()
    {
        var items = TrayIcon.MenuItems(State());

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
        Assert.DoesNotContain(items, item => item.Ticked && item.Choice is not (TrayChoice.DownloadExchangeRates or TrayChoice.PauseQueryHistory));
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
    public void No_two_choices_share_the_letter_that_chooses_them()
    {
        var letters = TrayIcon.MenuItems(State())
            .Where(item => item.Choice != TrayChoice.None)
            .Select(item => char.ToLowerInvariant(item.Text[item.Text.IndexOf('&') + 1]));

        Assert.Equal(letters.Count(), letters.Distinct().Count());
    }
}
