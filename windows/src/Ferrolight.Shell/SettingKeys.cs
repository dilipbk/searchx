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

    /// <summary>The keys that show the clipboard history at once, written as <see cref="Hotkey"/>; empty for none.</summary>
    public const string ClipboardHotkey = "clipboard.hotkey";

    /// <summary>Whether an ordinary Query finds open windows (ADR 0022); the core applies it itself.</summary>
    public const string ShowWindowsInSearch = "windows.show_in_search";

    /// <summary>The keys that list the open windows at once, written as <see cref="Hotkey"/>; empty for none.</summary>
    public const string WindowsHotkey = "windows.hotkey";

    /// <summary>The keys that show and hide the panel, such as "Win+Alt+Space"; the interface registers them (ADR 0008).</summary>
    public const string Hotkey = "general.hotkey";

    /// <summary>"system", "light" or "dark"; the interface applies it to its windows.</summary>
    public const string Theme = "general.theme";

    /// <summary>Whether Ferrolight starts at login; the interface applies it through the per-user Run key.</summary>
    public const string StartAtLogin = "general.start_at_login";

    /// <summary>The folders whose files and folders are found by name; the core indexes them itself.</summary>
    public const string IndexedFolders = "files.indexed_folders";

    /// <summary>Whether the PC's built-in drives are indexed too, while the user folder is; the core applies it itself.</summary>
    public const string BuiltInDrives = "files.built_in_drives";

    /// <summary>Folders inside those to leave out; the core applies it itself.</summary>
    public const string ExcludedFolders = "files.excluded_folders";

    /// <summary>The web search row's engine; the core applies it itself.</summary>
    public const string SearchEngine = "web.search_engine";

    /// <summary>The Quicklinks (ADR 0019), a list of tables, which the core changes one at a time.</summary>
    public const string Quicklinks = "web.quicklinks";

    /// <summary>The Snippets (ADR 0021), a list of tables, which the core changes one at a time.</summary>
    public const string Snippets = "snippets";

    /// <summary>The other Items with a Keyword or a hotkey (ADR 0020), a list of tables, which the core changes one at a time.</summary>
    public const string Items = "items";
}
