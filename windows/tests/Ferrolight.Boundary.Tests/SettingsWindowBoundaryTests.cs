using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>
/// What the settings window and first-run setup read and change through the
/// wrapper (ADR 0005): list settings, the file's problems, a damaged file, why a
/// change was refused, resetting, and the record that setup was finished.
/// </summary>
public sealed class SettingsWindowBoundaryTests : IDisposable
{
    private readonly TempFolder _data = new("settings-window");

    public void Dispose() => _data.Dispose();

    private string SettingsFile => Path.Combine(_data.Path, "settings.toml");

    private Core NewCore()
    {
        var core = new Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        return core;
    }

    [Fact]
    public void The_indexed_folders_are_a_list_that_is_read_changed_and_kept()
    {
        using (var core = NewCore())
        {
            Assert.Equal(["~"], core.SettingList("files.indexed_folders"));
            Assert.Empty(core.SettingList("files.excluded_folders")!);

            Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("files.indexed_folders", new[] { "~\\Documents", "D:\\Work" }));
            Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("files.excluded_folders", Array.Empty<string>()));

            Assert.Equal(["~\\Documents", "D:\\Work"], core.SettingList("files.indexed_folders"));
        }
        using var again = NewCore();
        Assert.Equal(["~\\Documents", "D:\\Work"], again.SettingList("files.indexed_folders"));
    }

    [Fact]
    public void A_list_is_refused_for_a_setting_that_is_not_a_list_and_there_is_nothing_without_a_data_folder()
    {
        using (var core = NewCore())
        {
            Assert.Equal(SetSettingOutcome.WrongType, core.SetSetting("general.theme", new[] { "dark" }));
            Assert.Empty(core.SettingList("general.theme")!);
        }
        using var bare = new Core();
        Assert.Null(bare.SettingList("files.indexed_folders"));
        Assert.Equal(SetSettingOutcome.Failed, bare.SetSetting("files.indexed_folders", new[] { "~" }));
    }

    [Fact]
    public void A_refused_change_says_why_until_the_next_one_is_saved()
    {
        using var core = NewCore();

        Assert.Equal(SetSettingOutcome.Invalid, core.SetSetting("general.hotkey", "K"));
        var refusal = core.SettingsRefusal;
        Assert.NotNull(refusal);
        Assert.Contains("modifier", refusal);

        Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("general.theme", "dark"));
        Assert.Null(core.SettingsRefusal);
    }

    [Fact]
    public void A_value_the_core_cannot_use_is_a_problem_on_its_line_and_the_others_still_apply()
    {
        File.WriteAllText(SettingsFile, "[general]\ntheme = \"purple\"\nstart_at_login = true\n");
        using var core = NewCore();

        var problem = Assert.Single(core.SettingsProblems());
        Assert.Equal("general.theme", problem.Key);
        Assert.Equal(2, problem.Line);
        Assert.Contains("system, light or dark", problem.Message);
        Assert.Equal("system", core.SettingText("general.theme"));
        Assert.True(core.SettingBool("general.start_at_login"));
        Assert.False(core.SettingsDamaged);
    }

    [Fact]
    public void A_file_that_is_not_toml_is_damaged_never_written_over_and_reset_keeps_it_beside_the_new_one()
    {
        const string Broken = "this is [not toml\n";
        File.WriteAllText(SettingsFile, Broken);
        using var core = NewCore();

        Assert.True(core.SettingsDamaged);
        Assert.Equal(SetSettingOutcome.Damaged, core.SetSetting("general.theme", "dark"));
        Assert.Equal(Broken, File.ReadAllText(SettingsFile));

        Assert.True(core.ResetSettings());

        Assert.False(core.SettingsDamaged);
        Assert.Empty(core.SettingsProblems());
        Assert.Equal(Broken, File.ReadAllText(SettingsFile + ".old"));
        Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("general.theme", "dark"));
    }

    [Fact]
    public void Setup_is_due_until_finished_and_the_record_is_kept_beside_the_settings()
    {
        using (var core = NewCore())
        {
            Assert.True(core.SetupDue);
            Assert.True(core.FinishSetup());
            Assert.False(core.SetupDue);
        }
        using var again = NewCore();
        Assert.False(again.SetupDue);
        Assert.DoesNotContain("setup", File.ReadAllText(SettingsFile));

        using var bare = new Core();
        Assert.False(bare.SetupDue);
        Assert.False(bare.FinishSetup());
    }
}

/// <summary>"Check for updates" through the wrapper (ADR 0006): the one address asked, and GitHub's answers read by the core.</summary>
public sealed class ReleaseCheckTests
{
    private static byte[] Fixture(string name) => File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "releases", name));

    [Fact]
    public void The_address_asked_is_the_latest_release_of_ferrolights_repository()
    {
        Assert.Equal("https://api.github.com/repos/dilipbk/searchx/releases/latest", Core.LatestReleaseUrl);
    }

    [Fact]
    public void A_newer_release_is_offered_with_its_version_and_page()
    {
        var outcome = Core.ReadLatestRelease(200, Fixture("latest-release-v0.2.0.json"), "0.1.0");

        Assert.Equal(ReleaseOutcomeKind.Newer, outcome.Kind);
        Assert.Equal("0.2.0", outcome.Version);
        Assert.StartsWith("https://github.com/", outcome.Page);
        Assert.Empty(outcome.Reason);
    }

    [Fact]
    public void The_same_version_is_up_to_date()
    {
        Assert.Equal(ReleaseOutcomeKind.UpToDate, Core.ReadLatestRelease(200, Fixture("latest-release-v0.2.0.json"), "0.2.0").Kind);
    }

    [Theory]
    [InlineData(404, "no-release-404.json", ReleaseOutcomeKind.NoReleaseYet)]
    [InlineData(403, "rate-limited-403.json", ReleaseOutcomeKind.RateLimited)]
    [InlineData(0, null, ReleaseOutcomeKind.Unreachable)]
    [InlineData(503, null, ReleaseOutcomeKind.Refused)]
    public void Each_answer_or_none_is_read_as_the_core_reads_it(int status, string? fixture, ReleaseOutcomeKind kind)
    {
        var outcome = Core.ReadLatestRelease(status, fixture is null ? "<html>busy</html>"u8 : Fixture(fixture), "0.1.0");

        Assert.Equal(kind, outcome.Kind);
        if (kind is ReleaseOutcomeKind.Unreachable or ReleaseOutcomeKind.RateLimited or ReleaseOutcomeKind.Refused)
        {
            Assert.NotEmpty(outcome.Reason);
        }
        if (kind == ReleaseOutcomeKind.Unreachable)
        {
            Assert.Contains("this computer", outcome.Reason);
        }
    }

    [Fact]
    public void The_short_answers_the_pictures_use_are_read_as_githubs()
    {
        const string Release = "{\"tag_name\":\"v0.2.0\",\"html_url\":\"https://github.com/dilipbk/searchx/releases/tag/v0.2.0\",\"draft\":false,\"prerelease\":false}";
        Assert.Equal(ReleaseOutcomeKind.Newer, Core.ReadLatestRelease(200, System.Text.Encoding.UTF8.GetBytes(Release), "0.1.0").Kind);
        Assert.Equal(ReleaseOutcomeKind.UpToDate, Core.ReadLatestRelease(200, System.Text.Encoding.UTF8.GetBytes(Release), "0.2.0").Kind);
        Assert.Equal(ReleaseOutcomeKind.NoReleaseYet, Core.ReadLatestRelease(404, "{\"message\":\"Not Found\"}"u8, "0.1.0").Kind);
        Assert.Equal(ReleaseOutcomeKind.RateLimited, Core.ReadLatestRelease(403, "{\"message\":\"API rate limit exceeded for 192.0.2.1.\"}"u8, "0.1.0").Kind);
    }

    [Fact]
    public void A_body_that_is_not_githubs_answer_is_unreadable()
    {
        Assert.Equal(ReleaseOutcomeKind.Unreadable, Core.ReadLatestRelease(200, "<html></html>"u8, "0.1.0").Kind);
    }
}
