using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// The text settings through the wrapper, and the search engine the web search
/// row uses: chosen in settings.toml, which the core reads on every search, so
/// nothing is sent until that Result is chosen and the app only opens its address.
/// </summary>
public sealed class SearchEngineTests : IDisposable
{
    private const string SearchEngine = "web.search_engine";

    private readonly TempFolder _data = new("engine");

    public void Dispose() => _data.Dispose();

    private static Result WebResult(Core core, string query) => Assert.Single(core.Search(query, 10), result => result.Kind == Kind.WebSearch);

    [Fact]
    public void Google_is_used_until_another_engine_is_chosen()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));

        Assert.Equal("google", core.SettingText(SearchEngine));
        var web = WebResult(core, "rust tauri");
        Assert.Equal("Google", web.Note);
        Assert.Equal("https://www.google.com/search?q=rust+tauri", web.Locator);
    }

    [Fact]
    public void The_engine_chosen_is_saved_and_the_row_follows_it_at_once()
    {
        using (var core = new Core())
        {
            Assert.True(core.SetDataDirectory(_data.Path));

            Assert.Equal(SetSettingOutcome.Saved, core.SetSetting(SearchEngine, "duckduckgo"));

            Assert.Equal("duckduckgo", core.SettingText(SearchEngine));
            var web = WebResult(core, "rust tauri");
            Assert.Equal("DuckDuckGo", web.Note);
            Assert.Equal("https://duckduckgo.com/?q=rust+tauri", web.Locator);
        }
        Assert.Contains("search_engine = \"duckduckgo\"", File.ReadAllText(Path.Combine(_data.Path, "settings.toml")));
    }

    [Fact]
    public void An_engine_edited_into_the_file_is_used_once_the_settings_are_read_again()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        var file = Path.Combine(_data.Path, "settings.toml");

        File.WriteAllText(file, File.ReadAllText(file).Replace("search_engine = \"google\"", "search_engine = \"bing\"", StringComparison.Ordinal));
        Assert.True(core.ReloadSettings());

        Assert.Equal("Bing", WebResult(core, "rust tauri").Note);
    }

    [Fact]
    public void An_engine_the_core_does_not_know_and_a_wrong_key_are_refused()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));

        Assert.Equal(SetSettingOutcome.Invalid, core.SetSetting(SearchEngine, "altavista"));
        Assert.Equal(SetSettingOutcome.WrongType, core.SetSetting("privacy.download_exchange_rates", "yes"));
        Assert.Equal(SetSettingOutcome.UnknownKey, core.SetSetting("web.no_such_thing", "x"));
        Assert.Equal("google", core.SettingText(SearchEngine));
        Assert.Null(core.SettingText("web.no_such_thing"));
    }

    [Fact]
    public void Without_a_data_folder_there_is_no_text_setting_and_the_row_uses_google()
    {
        using var core = new Core();

        Assert.Null(core.SettingText(SearchEngine));
        Assert.Equal(SetSettingOutcome.Failed, core.SetSetting(SearchEngine, "bing"));
        Assert.Equal("Google", WebResult(core, "rust").Note);
    }
}
