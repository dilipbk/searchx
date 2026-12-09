namespace Ferrolight.Shell;

/// <summary>
/// The dotted keys of the settings in settings.toml (ADR 0005) that this
/// interface reads or changes, as the Mac's SettingKey.
/// </summary>
public static class SettingKeys
{
    /// <summary>Whether the exchange rates are downloaded once a day (ADR 0006).</summary>
    public const string DownloadExchangeRates = "privacy.download_exchange_rates";

    /// <summary>Whether the person keeps a clipboard history; not set until they choose, and off until then.</summary>
    public const string KeepClipboardHistory = "clipboard.keep_history";

    /// <summary>How many days unpinned clipboard entries are kept, 1 to 365; the core applies it itself.</summary>
    public const string ClipboardKeepDays = "clipboard.keep_days";
}
