using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>How an app's locator, its AppUserModelID, is opened.</summary>
public class AppLocatorTests
{
    [Theory]
    [InlineData("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", @"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")]
    [InlineData(@"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", @"shell:AppsFolder\{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe")]
    [InlineData("Chrome", @"shell:AppsFolder\Chrome")]
    public void An_app_opens_through_starts_app_list(string locator, string address)
    {
        Assert.Equal(address, AppLocator.OpenAddress(locator));
    }

    [Theory]
    [InlineData("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", true)]
    [InlineData("Chrome._crx_agimnkijcaahngcdmfeangaknmldooml", false)]
    [InlineData(@"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", false)]
    [InlineData("steam://rungameid/570", false)]
    public void A_store_app_is_told_by_its_package_family_and_app_id(string locator, bool packaged)
    {
        Assert.Equal(packaged, AppLocator.IsPackaged(locator));
    }
}
