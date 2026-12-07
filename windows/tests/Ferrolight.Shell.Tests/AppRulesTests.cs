using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Which of the entries Start's app list holds are apps, as AppRules decides from what the shell reports for each.</summary>
public class AppRulesTests
{
    private const string ProgramFiles = "{6D809377-6AF0-444B-8957-A3773F02200E}";
    private const string System32 = "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}";

    private static IReadOnlyList<Item> Select(params ShellApp[] entries) => AppRules.Select(entries);

    [Fact]
    public void A_store_app_is_kept_by_its_app_user_model_id()
    {
        var items = Select(new ShellApp("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", null, null));
        Assert.Equal([new Item("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App")], items);
    }

    [Fact]
    public void A_desktop_app_is_kept_by_its_app_user_model_id_not_its_target()
    {
        var firefox = new ShellApp("Firefox", "308046B0AF4A39CB", @"C:\Program Files\Mozilla Firefox\firefox.exe", "");
        var code = new ShellApp("Visual Studio Code", ProgramFiles + @"\Microsoft VS Code\Code.exe", @"C:\Program Files\Microsoft VS Code\Code.exe", null);
        Assert.Equal(
            [new Item("Firefox", "308046B0AF4A39CB"), new Item("Visual Studio Code", ProgramFiles + @"\Microsoft VS Code\Code.exe")],
            Select(firefox, code));
    }

    [Theory]
    [InlineData(@"C:\Windows\System32\cmd.exe")]
    [InlineData(@"C:\Windows\System32\compmgmt.msc")]
    [InlineData(@"C:\Windows\System32\desk.cpl")]
    [InlineData(@"C:\Tools\build.cmd")]
    [InlineData(@"C:\Tools\start.bat")]
    [InlineData(@"C:\Users\person\AppData\Local\Programs\Thing\Thing.EXE")]
    [InlineData("::{26EE0668-A00A-44D7-9371-BEB064C98683}")]
    [InlineData(@"C:\Users\person\Projects")]
    public void Shortcuts_to_programs_tools_and_places_are_kept(string target)
    {
        Assert.Single(Select(new ShellApp("Something", "Something.Id", target, null)));
    }

    [Theory]
    [InlineData(@"C:\Program Files\Thing\readme.txt")]
    [InlineData(@"C:\Program Files\Thing\README.md")]
    [InlineData(@"C:\Program Files\Thing\Licence.rtf")]
    [InlineData(@"C:\Program Files\Thing\Manual.pdf")]
    [InlineData(@"C:\Program Files\Thing\Help.chm")]
    [InlineData(@"C:\Program Files\Thing\Help.hlp")]
    [InlineData(@"C:\Program Files\Thing\index.html")]
    [InlineData(@"C:\Program Files\Thing\index.htm")]
    [InlineData(@"C:\Program Files\Thing\changes.log")]
    [InlineData(@"C:\Program Files\Thing\settings.ini")]
    [InlineData(@"C:\Program Files\Thing\notes.xml")]
    public void Shortcuts_to_documents_are_left_out(string target)
    {
        Assert.Empty(Select(new ShellApp("Something", "Something.Id", target, null)));
    }

    [Theory]
    [InlineData("https://www.example.com/support")]
    [InlineData("http://example.com")]
    [InlineData("HTTPS://EXAMPLE.COM")]
    [InlineData("ftp://ftp.example.com/pub")]
    // A browser opens these too: PostgreSQL's documentation shortcuts.
    [InlineData(@"file://C:\Program Files\PostgreSQL\17/doc/installation-notes.html")]
    [InlineData(@"file://C:\Program Files\PostgreSQL\17/pgAdmin 4/docs/en_US/html/")]
    public void Links_to_web_pages_are_left_out(string target)
    {
        Assert.Empty(Select(new ShellApp("Example website", "Example.Web", target, null)));
        Assert.Empty(Select(new ShellApp("Example website", target, null, null)));
    }

    [Theory]
    [InlineData("steam://rungameid/570")]
    [InlineData("com.epicgames.launcher://apps/Fortnite?action=launch")]
    public void Links_that_open_another_app_are_kept(string target)
    {
        Assert.Single(Select(new ShellApp("A game", target, null, null)));
        Assert.Single(Select(new ShellApp("A game", "Game.Id", target, null)));
    }

    [Theory]
    [InlineData("Thing", @"C:\Program Files\Thing\unins000.exe", null)]
    [InlineData("Thing", @"C:\Program Files\Thing\Uninstall.exe", null)]
    [InlineData("Thing", @"C:\Program Files\Thing\uninstall-thing.exe", null)]
    [InlineData("Thing", @"C:\Windows\System32\msiexec.exe", "/x {12345678-1234-1234-1234-123456789012}")]
    [InlineData("Thing", @"C:\Windows\System32\MsiExec.exe", "/uninstall {12345678-1234-1234-1234-123456789012}")]
    [InlineData("Uninstall Thing", @"C:\Program Files\Thing\thing.exe", "--remove")]
    [InlineData("Remove Thing", @"C:\Program Files\Thing\setup.exe", "-r")]
    public void Uninstallers_are_left_out(string name, string target, string? arguments)
    {
        Assert.Empty(Select(new ShellApp(name, "Thing.Uninstall", target, arguments)));
    }

    [Theory]
    [InlineData("Visual Studio Installer", @"C:\Program Files (x86)\Microsoft Visual Studio\Installer\setup.exe")]
    [InlineData("Thing Setup", @"C:\Program Files\Thing\setup.exe")]
    [InlineData("Remote Desktop Connection", @"C:\Windows\System32\mstsc.exe")]
    [InlineData("Uninstalled Games", @"C:\Games\games.exe")]
    public void Installers_and_names_that_only_look_alike_are_kept(string name, string target)
    {
        Assert.Single(Select(new ShellApp(name, "Thing.Id", target, null)));
    }

    [Fact]
    public void A_shortcut_with_no_target_is_judged_by_its_app_user_model_id()
    {
        Assert.Empty(Select(new ShellApp("Read me", ProgramFiles + @"\Thing\readme.txt", null, null)));
        Assert.Single(Select(new ShellApp("Character Map", System32 + @"\charmap.exe", null, null)));
        Assert.Single(Select(new ShellApp("Word", "Microsoft.Office.WINWORD.EXE.15", null, null)));
    }

    [Fact]
    public void Entries_without_a_name_or_an_id_are_left_out()
    {
        Assert.Empty(Select(new ShellApp("", "Thing.Id", null, null), new ShellApp("  ", "Thing.Id", null, null), new ShellApp("Thing", "", null, null)));
    }

    [Fact]
    public void Names_are_trimmed()
    {
        Assert.Equal("Thing", Select(new ShellApp("  Thing ", "Thing.Id", null, null))[0].Name);
    }

    [Fact]
    public void The_same_app_user_model_id_is_listed_once()
    {
        var items = Select(
            new ShellApp("Thing", "Thing.Id", @"C:\Program Files\Thing\thing.exe", null),
            new ShellApp("Thing", "thing.id", @"C:\Program Files\Thing\thing.exe", null));
        Assert.Single(items);
    }

    [Fact]
    public void Two_shortcuts_to_the_same_program_without_arguments_are_listed_once_keeping_the_named_id()
    {
        var items = Select(
            new ShellApp("Thing", ProgramFiles + @"\Thing\thing.exe", @"C:\Program Files\Thing\thing.exe", null),
            new ShellApp("Thing", "Vendor.Thing", @"C:\Program Files\Thing\Thing.exe", ""));
        Assert.Equal([new Item("Thing", "Vendor.Thing")], items);
    }

    [Fact]
    public void Shortcuts_to_the_same_program_with_different_arguments_are_different_apps()
    {
        // Chrome's web apps all start chrome_proxy.exe, each with its own app.
        const string proxy = @"C:\Program Files\Google\Chrome\Application\chrome_proxy.exe";
        var items = Select(
            new ShellApp("Google Chrome", "Chrome", @"C:\Program Files\Google\Chrome\Application\chrome.exe", null),
            new ShellApp("YouTube", "Chrome._crx_agimnkijcaahngcdmfeangaknmldooml", proxy, "--profile-directory=Default --app-id=agimnkijcaahngcdmfeangaknmldooml"),
            new ShellApp("Gmail", "Chrome._crx_fmgjjmmmlfnkbppncabfkddbjimcfncm", proxy, "--profile-directory=Default --app-id=fmgjjmmmlfnkbppncabfkddbjimcfncm"));
        Assert.Equal(["Google Chrome", "YouTube", "Gmail"], items.Select(i => i.Name));
    }

    [Fact]
    public void A_desktop_and_a_store_edition_with_the_same_name_are_both_kept()
    {
        var items = Select(
            new ShellApp("Spotify", "Spotify", @"C:\Users\person\AppData\Roaming\Spotify\Spotify.exe", null),
            new ShellApp("Spotify", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", null, null));
        Assert.Equal(2, items.Count);
    }

    [Fact]
    public void Apps_are_listed_in_the_order_the_shell_gave_them()
    {
        var items = Select(
            new ShellApp("Zed", "Zed.Id", null, null),
            new ShellApp("Alpha", "Alpha.Id", null, null));
        Assert.Equal(["Zed", "Alpha"], items.Select(i => i.Name));
    }

    [Fact]
    public void The_core_finds_the_apps_by_name_and_initials()
    {
        using var core = new Boundary.Core();
        Assert.True(core.ReplaceItems(Kind.App, Select(
            new ShellApp("Visual Studio Code", ProgramFiles + @"\Microsoft VS Code\Code.exe", @"C:\Program Files\Microsoft VS Code\Code.exe", null),
            new ShellApp("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", null, null))));
        var vsc = core.Search("vsc", 5);
        Assert.Equal("Visual Studio Code", vsc[0].Name);
        Assert.Equal(Kind.App, vsc[0].Kind);
        Assert.Equal(ProgramFiles + @"\Microsoft VS Code\Code.exe", vsc[0].Locator);
        Assert.Equal("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", core.Search("calc", 5)[0].Locator);
    }
}
