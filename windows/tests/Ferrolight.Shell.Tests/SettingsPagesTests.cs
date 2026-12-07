using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The fixed list of Windows Settings pages handed to the core as Items.</summary>
public class SettingsPagesTests
{
    [Fact]
    public void Every_page_opens_by_an_ms_settings_address()
    {
        Assert.NotEmpty(SettingsPages.Items);
        Assert.All(SettingsPages.Items, page => Assert.Matches("^ms-settings:[a-z0-9-]+$", page.Locator));
    }

    [Fact]
    public void Names_and_addresses_are_each_listed_once()
    {
        Assert.Equal(SettingsPages.Items.Count, SettingsPages.Items.Select(p => p.Name.ToLowerInvariant()).Distinct().Count());
        Assert.Equal(SettingsPages.Items.Count, SettingsPages.Items.Select(p => p.Locator).Distinct().Count());
    }

    [Fact]
    public void The_everyday_pages_are_there()
    {
        var byName = SettingsPages.Items.ToDictionary(p => p.Name, p => p.Locator);
        Assert.Equal("ms-settings:display", byName["Display"]);
        Assert.Equal("ms-settings:sound", byName["Sound"]);
        Assert.Equal("ms-settings:bluetooth", byName["Bluetooth & devices"]);
        Assert.Equal("ms-settings:network-wifi", byName["Wi-Fi"]);
        Assert.Equal("ms-settings:windowsupdate", byName["Windows Update"]);
        Assert.Equal("ms-settings:defaultapps", byName["Default apps"]);
    }

    [Fact]
    public void Pages_are_named_as_current_Windows_11_names_them()
    {
        var byName = SettingsPages.Items.ToDictionary(p => p.Name, p => p.Locator);
        // Called Phone Link before Windows 11 24H2.
        Assert.Equal("ms-settings:mobile-devices", byName["Mobile devices"]);
        Assert.DoesNotContain("Phone Link", byName.Keys);
    }

    [Fact]
    public void Searching_finds_a_page_by_name()
    {
        using var core = new Boundary.Core();
        Assert.True(core.ReplaceItems(Kind.Settings, SettingsPages.Items));
        var first = core.Search("windows update", 10)[0];
        Assert.Equal("Windows Update", first.Name);
        Assert.Equal(Kind.Settings, first.Kind);
    }
}
