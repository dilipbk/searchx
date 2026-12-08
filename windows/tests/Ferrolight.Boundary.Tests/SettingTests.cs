using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>The true-or-false settings through the wrapper, which the notification-area menu turns on and off.</summary>
public sealed class SettingTests : IDisposable
{
    private const string DownloadExchangeRates = "privacy.download_exchange_rates";

    private readonly string _folder = Path.Combine(Path.GetTempPath(), $"ferrolight-settings-{Guid.NewGuid():N}");

    public void Dispose()
    {
        if (Directory.Exists(_folder))
        {
            Directory.Delete(_folder, recursive: true);
        }
    }

    [Fact]
    public void Without_a_data_folder_there_are_no_settings_to_read_or_change()
    {
        using var core = new Core();

        Assert.Null(core.SettingBool(DownloadExchangeRates));
        Assert.Equal(SetSettingOutcome.Failed, core.SetSetting(DownloadExchangeRates, false));
    }

    [Fact]
    public void Turning_the_exchange_rate_download_off_is_saved_and_stops_it_being_due()
    {
        using (var core = new Core())
        {
            Assert.True(core.SetDataDirectory(_folder));
            Assert.True(core.SettingBool(DownloadExchangeRates));
            Assert.True(core.ExchangeRatesDue());

            Assert.Equal(SetSettingOutcome.Saved, core.SetSetting(DownloadExchangeRates, false));

            Assert.False(core.SettingBool(DownloadExchangeRates));
            Assert.False(core.ExchangeRatesDue());
        }

        using var started = new Core();
        Assert.True(started.SetDataDirectory(_folder));
        Assert.False(started.SettingBool(DownloadExchangeRates));
    }

    [Fact]
    public void A_key_that_is_not_a_setting_is_refused()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_folder));

        Assert.Null(core.SettingBool("privacy.no_such_thing"));
        Assert.Equal(SetSettingOutcome.UnknownKey, core.SetSetting("privacy.no_such_thing", true));
    }
}
