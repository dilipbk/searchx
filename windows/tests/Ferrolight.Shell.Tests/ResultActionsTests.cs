using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What Ctrl+K lists for each Result, and which can run as administrator, as the Mac's ResultActionsTests.</summary>
public sealed class ResultActionsTests
{
    private static readonly ShellApp Cmd = new("Command Prompt", @"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", @"C:\Windows\System32\cmd.exe", null);
    private static readonly ShellApp Calculator = new("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", null, null);
    private static readonly ShellApp Steam = new("Some Game", "Valve.Steam.Game", "steam://rungameid/1", null);

    private static Result App(ShellApp app) => new(app.Name, app.Aumid, Kind.App, Tier.ExactName);

    private static Result File(string path) => new(Path.GetFileName(path.Replace('\\', '/')), path, Kind.File, Tier.ExactName);

    [Fact]
    public void A_desktop_app_can_be_revealed_its_program_path_copied_and_run_as_administrator()
    {
        Assert.Equal(
            [ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.RunAsAdministrator, ResultAction.SetKeys, ResultAction.TogglePreview],
            ResultActions.For(App(Cmd), Cmd, powerShellCommand: null));
        Assert.Equal(@"C:\Windows\System32\cmd.exe", ResultActions.PathOf(App(Cmd), Cmd));
    }

    [Fact]
    public void A_store_app_or_one_that_starts_no_program_can_only_be_opened_and_its_name_copied()
    {
        Assert.Equal([ResultAction.Choose, ResultAction.CopyName, ResultAction.SetKeys, ResultAction.TogglePreview], ResultActions.For(App(Calculator), Calculator, null));
        Assert.Equal([ResultAction.Choose, ResultAction.CopyName, ResultAction.SetKeys, ResultAction.TogglePreview], ResultActions.For(App(Steam), Steam, null));
        Assert.Equal([ResultAction.Choose, ResultAction.CopyName, ResultAction.SetKeys, ResultAction.TogglePreview], ResultActions.For(App(Cmd), app: null, null));
        Assert.Null(ResultActions.PathOf(App(Calculator), Calculator));
    }

    [Fact]
    public void A_file_and_a_folder_can_be_revealed_copied_and_opened_with_another_app()
    {
        Assert.Equal(
            [ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.OpenWith, ResultAction.SetKeys, ResultAction.TogglePreview],
            ResultActions.For(File(@"C:\Users\me\notes.txt"), null, null));
        Assert.Equal(
            [ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.OpenWith, ResultAction.SetKeys, ResultAction.TogglePreview],
            ResultActions.For(new Result("Tools", @"C:\Users\me\Tools", Kind.Folder, Tier.ExactName), null, null));
        Assert.Equal(@"C:\Users\me\notes.txt", ResultActions.PathOf(File(@"C:\Users\me\notes.txt"), null));
    }

    [Theory]
    [InlineData(@"C:\Users\me\setup.exe")]
    [InlineData(@"C:\Users\me\build.BAT")]
    [InlineData(@"C:\Users\me\fix.cmd")]
    [InlineData(@"C:\Users\me\compmgmt.msc")]
    [InlineData(@"C:\Users\me\timedate.Cpl")]
    public void Programs_batch_scripts_consoles_and_control_panel_items_run_as_administrator(string path)
    {
        Assert.Contains(ResultAction.RunAsAdministrator, ResultActions.For(File(path), null, null));
        Assert.Equal(new ElevatedLaunch(path, "", @"C:\Users\me"), RunAsAdministrator.Launch(File(path), null, null));
    }

    [Theory]
    [InlineData(@"C:\Users\me\notes.txt")]
    [InlineData(@"C:\Users\me\setup.msi")]
    [InlineData(@"C:\Users\me\exe")]
    [InlineData(@"C:\Users\me\run.vbs")]
    public void Other_files_do_not(string path)
    {
        Assert.DoesNotContain(ResultAction.RunAsAdministrator, ResultActions.For(File(path), null, null));
        Assert.Null(RunAsAdministrator.Launch(File(path), null, null));
    }

    [Fact]
    public void A_folder_never_runs_as_administrator_whatever_its_name()
    {
        var folder = new Result("tools.exe", @"C:\Users\me\tools.exe", Kind.Folder, Tier.ExactName);
        Assert.DoesNotContain(ResultAction.RunAsAdministrator, ResultActions.For(folder, null, null));
    }

    /// <summary>What Windows registers as "Run with PowerShell" for .ps1 files.</summary>
    private const string RunWithPowerShell =
        "\"C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\" \"-Command\" \"if((Get-ExecutionPolicy ) -ne 'AllSigned') { Set-ExecutionPolicy -Scope Process Bypass }; & '%1'\"";

    [Fact]
    public void A_powershell_script_runs_as_administrator_through_the_command_windows_registers_for_it()
    {
        var script = File(@"C:\Users\me\fix things.ps1");

        Assert.Contains(ResultAction.RunAsAdministrator, ResultActions.For(script, null, RunWithPowerShell));
        Assert.Equal(
            new ElevatedLaunch(
                @"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
                "\"-Command\" \"if((Get-ExecutionPolicy ) -ne 'AllSigned') { Set-ExecutionPolicy -Scope Process Bypass }; & 'C:\\Users\\me\\fix things.ps1'\"",
                @"C:\Users\me"),
            RunAsAdministrator.Launch(script, null, RunWithPowerShell));
    }

    [Fact]
    public void Without_a_command_registered_for_it_a_powershell_script_does_not()
    {
        var script = File(@"C:\Users\me\fix.ps1");
        Assert.DoesNotContain(ResultAction.RunAsAdministrator, ResultActions.For(script, null, null));
        Assert.Null(RunAsAdministrator.Launch(script, null, ""));
    }

    [Fact]
    public void A_command_without_quotes_is_split_at_its_first_space()
    {
        Assert.Equal(
            new ElevatedLaunch(@"C:\ps.exe", "-File \"C:\\Users\\me\\a.ps1\"", @"C:\Users\me"),
            RunAsAdministrator.Launch(File(@"C:\Users\me\a.ps1"), null, "C:\\ps.exe -File \"%1\""));
    }

    [Fact]
    public void A_desktop_app_runs_its_program_with_its_shortcuts_arguments_in_its_programs_folder()
    {
        var edge = new ShellApp("Docs", "Chrome._crx_docs", @"C:\Program Files\Google\Chrome\Application\chrome.exe", "--app-id=docs");

        Assert.Equal(
            new ElevatedLaunch(@"C:\Program Files\Google\Chrome\Application\chrome.exe", "--app-id=docs", @"C:\Program Files\Google\Chrome\Application"),
            RunAsAdministrator.Launch(App(edge), edge, null));
        Assert.Null(RunAsAdministrator.Launch(App(Calculator), Calculator, null));
    }

    [Fact]
    public void A_clipboard_entry_lists_its_own_actions()
    {
        var plain = new Result("note", "", Kind.Clipboard, Tier.None, Entry: new ClipboardEntry(1, DateTimeOffset.Now, "", ContentKind.Text, false));
        var rich = plain with { Entry = new ClipboardEntry(2, DateTimeOffset.Now, "", ContentKind.RichText, true) };

        Assert.Equal([ResultAction.Choose, ResultAction.TogglePin, ResultAction.Delete, ResultAction.SaveAsSnippet, ResultAction.TogglePreview], ResultActions.For(plain, null, null));
        Assert.Equal([ResultAction.Choose, ResultAction.PasteWithFormatting, ResultAction.TogglePin, ResultAction.Delete, ResultAction.SaveAsSnippet, ResultAction.TogglePreview], ResultActions.For(rich, null, null));
        var colour = plain with { Entry = plain.Entry! with { Type = EntryType.Colour } };
        Assert.Equal(
            [ResultAction.Choose, ResultAction.CopyAsHex, ResultAction.CopyAsRgb, ResultAction.CopyAsHsl, ResultAction.CopyAsOklch, ResultAction.TogglePin, ResultAction.Delete, ResultAction.SaveAsSnippet, ResultAction.TogglePreview],
            ResultActions.For(colour, null, null));
        var image = plain with { Entry = plain.Entry! with { Content = ContentKind.Image, Type = EntryType.Image } };
        Assert.Equal([ResultAction.Choose, ResultAction.TogglePin, ResultAction.Delete, ResultAction.TogglePreview], ResultActions.For(image, null, null));
        Assert.Equal(("Save as snippet…", null), (ResultAction.SaveAsSnippet.Title(plain), ResultAction.SaveAsSnippet.Shortcut()));
        Assert.Equal("Copy as OKLCH", ResultAction.CopyAsOklch.Title(colour));
        Assert.Equal("Pin", ResultAction.TogglePin.Title(plain));
        Assert.Equal("Unpin", ResultAction.TogglePin.Title(rich));
    }

    [Theory]
    [InlineData(Kind.Answer, "Copy answer")]
    [InlineData(Kind.Suggestion, "Use suggestion")]
    [InlineData(Kind.Scope, "Search in it")]
    [InlineData(Kind.WebSearch, "Search the web")]
    public void Everything_else_lists_only_what_enter_does(Kind kind, string title)
    {
        var result = new Result("x", "x", kind, Tier.None, Copied: "1");
        Assert.Equal([ResultAction.Choose], ResultActions.For(result, null, null));
        Assert.Equal(title, ResultAction.Choose.Title(result));
    }

    [Theory]
    [InlineData(Kind.Settings, "Open in Settings")]
    [InlineData(Kind.Command, "Run")]
    public void A_settings_page_and_a_command_can_be_given_a_keyword_or_a_hotkey(Kind kind, string title)
    {
        var result = new Result("x", "x", kind, Tier.None);
        Assert.Equal([ResultAction.Choose, ResultAction.SetKeys], ResultActions.For(result, null, null));
        Assert.Equal(title, ResultAction.Choose.Title(result));
    }

    [Fact]
    public void A_quicklink_that_waits_for_its_words_is_used_not_opened()
    {
        var waits = new Result("Google", "https://www.google.com/search?q={query}", Kind.Quicklink, Tier.None, Fill: "g ");
        Assert.Equal("Use quicklink", ResultAction.Choose.Title(waits));
        // There is no address to copy until it has them.
        Assert.Equal([ResultAction.Choose, ResultAction.SetKeys, ResultAction.EditInSettings], ResultActions.For(waits, null, null));
    }

    [Fact]
    public void A_quicklink_lists_copying_its_address_and_editing_it_in_settings()
    {
        var google = new Result("Google", "https://www.google.com/search?q=rust", Kind.Quicklink, Tier.None, Words: "rust");

        var actions = ResultActions.For(google, null, null);

        Assert.Equal([ResultAction.Choose, ResultAction.CopyPath, ResultAction.SetKeys, ResultAction.EditInSettings], actions);
        Assert.Equal(["Open", "Copy address", "Set keyword or hotkey…", "Edit in Settings"], actions.Select(action => action.Title(google)));
        Assert.Equal(["Enter", "Ctrl+Shift+C", null, null], actions.Select(action => action.Shortcut()));
        Assert.Equal(google.Locator, ResultActions.PathOf(google, null));
    }

    [Fact]
    public void A_snippet_lists_pasting_copying_and_changing_it()
    {
        var address = new Result("Address", "Address", Kind.Snippet, Tier.ExactName, Note: "12 Example Street", Keyword: "addr");

        var actions = ResultActions.For(address, null, null);

        Assert.Equal(["Paste", "Copy", "Set keyword or hotkey…", "Edit in Settings", "Show Preview"], actions.Select(action => action.Title(address)));
        Assert.Equal(["Enter", null, null, null, "Alt+P"], actions.Select(action => action.Shortcut()));
    }

    [Fact]
    public void An_app_a_file_and_a_folder_list_showing_or_hiding_the_preview_last()
    {
        var file = File(@"C:\Users\me\setup.exe");
        var folder = new Result("Tools", @"C:\Users\me\Tools", Kind.Folder, Tier.ExactName);
        Assert.Equal(ResultAction.TogglePreview, ResultActions.For(file, null, null)[^1]);
        Assert.Equal(ResultAction.TogglePreview, ResultActions.For(folder, null, null)[^1]);
        Assert.Equal(ResultAction.TogglePreview, ResultActions.For(App(Calculator), Calculator, null)[^1]);
        Assert.Equal("Show Preview", ResultAction.TogglePreview.Title(file));
        Assert.Equal("Show Preview", ResultAction.TogglePreview.Title(file, showsPreview: false));
        Assert.Equal("Hide Preview", ResultAction.TogglePreview.Title(file, showsPreview: true));
        Assert.Equal("Alt+P", ResultAction.TogglePreview.Shortcut());
    }

    [Fact]
    public void A_notice_lists_nothing()
    {
        Assert.Empty(ResultActions.For(new Result("No calculations yet", "=", Kind.Answer, Tier.None, IsChoosable: false), null, null));
    }

    [Fact]
    public void Each_action_is_worded_with_its_keys()
    {
        var file = File(@"C:\Users\me\notes.txt");
        Assert.Equal(
            [("Open", "Enter"), ("Reveal in File Explorer", "Ctrl+Enter"), ("Copy path", "Ctrl+Shift+C"), ("Copy name", null), ("Open with…", null), ("Set keyword or hotkey…", null), ("Show Preview", "Alt+P")],
            ResultActions.For(file, null, null).Select(action => (action.Title(file), action.Shortcut())));
        Assert.Equal("Ctrl+Shift+Enter", ResultAction.RunAsAdministrator.Shortcut());
        Assert.Equal("Run as administrator", ResultAction.RunAsAdministrator.Title(file));
        Assert.Equal("Alt+Enter", ResultAction.PasteWithFormatting.Shortcut());
        Assert.Equal("Ctrl+P", ResultAction.TogglePin.Shortcut());
        Assert.Equal("Ctrl+Delete", ResultAction.Delete.Shortcut());
    }
}

/// <summary>The apps Open with lists, as the Mac orders them.</summary>
public sealed class OpenWithAppTests
{
    [Fact]
    public void The_default_comes_first_then_the_others_by_name_each_program_once()
    {
        var ordered = OpenWithApp.Ordered(
        [
            new("WordPad", @"C:\Program Files\Windows NT\Accessories\wordpad.exe", false),
            new("notepad++", @"C:\Program Files\Notepad++\notepad++.exe", false),
            new("Notepad", @"C:\Windows\System32\notepad.exe", true),
            new("Notepad", @"c:\windows\system32\NOTEPAD.EXE", false),
        ]);

        Assert.Equal(["Notepad", "notepad++", "WordPad"], ordered.Select(app => app.Name));
        Assert.True(ordered[0].IsDefault);
    }
}
