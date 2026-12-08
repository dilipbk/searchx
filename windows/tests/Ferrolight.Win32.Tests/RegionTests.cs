using System.Runtime.InteropServices;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The country or region Windows is set to, which decides what a currency name
/// several countries share means, read at launch and again whenever it changes.
/// </summary>
public class RegionTests
{
    [Fact]
    public void The_region_is_two_letters_a_number_or_nothing()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "The region needs Windows.");

        Assert.Matches("^([A-Z]{2}|[0-9]{3})?$", Region.Code());
    }

    [Fact]
    public void A_change_in_Language_and_region_is_one_to_follow()
    {
        // Windows sends WM_SETTINGCHANGE to every top-level window, naming "intl" for these settings.
        Assert.True(ChangedBy(Messages.SettingChange, "intl"));
    }

    [Fact]
    public void Other_settings_changing_are_not()
    {
        Assert.False(ChangedBy(Messages.SettingChange, "Environment"));
        Assert.False(ChangedBy(Messages.SettingChange, "ImmersiveColorSet"));
        Assert.False(ChangedBy(Messages.SettingChange, "intlx"));
        Assert.False(Region.ChangedBy(Messages.SettingChange, 0), "a change that names no section");
    }

    [Fact]
    public void Nor_is_another_message_that_happens_to_carry_the_same_text()
    {
        Assert.False(ChangedBy(Messages.ShowPanel, "intl"));
    }

    private static bool ChangedBy(uint message, string section)
    {
        var text = Marshal.StringToHGlobalUni(section);
        try
        {
            return Region.ChangedBy(message, text);
        }
        finally
        {
            Marshal.FreeHGlobal(text);
        }
    }
}
