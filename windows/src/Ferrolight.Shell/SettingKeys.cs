namespace Ferrolight.Shell;

/// <summary>
/// The dotted keys of the settings in settings.toml (ADR 0005) that this
/// interface reads or changes, as the Mac's SettingKey.
/// </summary>
public static class SettingKeys
{
    /// <summary>Whether the exchange rates are downloaded once a day (ADR 0006).</summary>
    public const string DownloadExchangeRates = "privacy.download_exchange_rates";
}
