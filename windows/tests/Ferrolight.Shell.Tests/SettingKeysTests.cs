using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The keys of the settings the interface reads and changes, as the Mac's SettingKey.</summary>
public class SettingKeysTests
{
    [Fact]
    public void The_core_knows_every_key()
    {
        using var data = new TempFolder("setting-keys");
        using var core = new Boundary.Core();
        Assert.True(core.SetDataDirectory(data.Path));

        Assert.NotNull(core.SettingBool(SettingKeys.DownloadExchangeRates));
        Assert.NotNull(core.SettingNumber(SettingKeys.ClipboardKeepDays));
        // Not set until the person chooses, but a key the core takes.
        Assert.Null(core.SettingBool(SettingKeys.KeepClipboardHistory));
        Assert.Equal(Boundary.SetSettingOutcome.Saved, core.SetSetting(SettingKeys.KeepClipboardHistory, false));
    
    }

    [Fact]
    public void The_settings_window_reads_every_setting_by_a_key_the_core_knows()
    {
        using var data = new TempFolder("setting-keys-all");
        using var core = new Boundary.Core();
        Assert.True(core.SetDataDirectory(data.Path));

        Assert.Equal("Alt+Space", core.SettingText(SettingKeys.Hotkey));
        Assert.Equal("system", core.SettingText(SettingKeys.Theme));
        Assert.False(core.SettingBool(SettingKeys.StartAtLogin));
        Assert.Equal(["~"], core.SettingList(SettingKeys.IndexedFolders));
        Assert.True(core.SettingBool(SettingKeys.BuiltInDrives));
        Assert.Empty(core.SettingList(SettingKeys.ExcludedFolders)!);
        Assert.Equal("google", core.SettingText(SettingKeys.SearchEngine));
        Assert.True(core.SettingBool(SettingKeys.ShowWindowsInSearch));
        // Empty until the person chooses keys, but a key the core takes.
        Assert.Equal(Boundary.SetSettingOutcome.Saved, core.SetSetting(SettingKeys.WindowsHotkey, "Ctrl+Alt+W"));
        Assert.Equal(Boundary.SetSettingOutcome.Saved, core.SetSetting(SettingKeys.ClipboardHotkey, "Ctrl+Alt+V"));
        Assert.Equal("Ctrl+Alt+V", core.SettingText(SettingKeys.ClipboardHotkey));
    }
}
