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
}
