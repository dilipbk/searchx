using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// Reading the settings file again, as the app does when it changes on disk:
/// a setting changed by hand in a text editor applies without a restart.
/// </summary>
public sealed class ReloadSettingsTests : IDisposable
{
    private const string DownloadExchangeRates = "privacy.download_exchange_rates";

    private readonly TempFolder _data = new("reload-settings");

    public void Dispose() => _data.Dispose();

    [Fact]
    public void A_setting_changed_by_hand_in_the_file_applies_once_it_is_read_again()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.True(core.SettingBool(DownloadExchangeRates));
        Assert.True(core.ExchangeRatesDue());

        File.WriteAllText(_data.At("settings.toml"), "[privacy]\ndownload_exchange_rates = false\n");
        Assert.True(core.SettingBool(DownloadExchangeRates), "nothing changes until the file is read again");

        Assert.True(core.ReloadSettings());

        Assert.False(core.SettingBool(DownloadExchangeRates));
        Assert.False(core.ExchangeRatesDue());
    }

    [Fact]
    public void The_core_says_where_its_settings_file_is()
    {
        using var core = new Core();
        Assert.Null(core.SettingsPath);

        Assert.True(core.SetDataDirectory(_data.Path));

        Assert.Equal(_data.At("settings.toml"), core.SettingsPath);
    }

    [Fact]
    public void Without_a_data_folder_there_is_no_file_to_read_again()
    {
        using var core = new Core();

        Assert.False(core.ReloadSettings());
    }
}
