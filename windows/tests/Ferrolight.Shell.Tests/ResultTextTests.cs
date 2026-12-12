using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What a Result says beyond its name, and what Narrator reads out for it, as on the Mac.</summary>
public class ResultTextTests
{
    private static readonly Result Bluetooth = new("Bluetooth & devices", "ms-settings:bluetooth", Kind.Settings, Tier.NamePrefix);
    private static readonly Result Web = new("zzqqxx", "https://www.google.com/search?q=zzqqxx", Kind.WebSearch, Tier.None, Lead: "Search the web for", Note: "Google");

    [Fact]
    public void An_item_has_no_line_under_its_name()
    {
        Assert.Null(ResultText.Subtitle(Bluetooth));
        Assert.Null(ResultText.Subtitle(Bluetooth with { Kind = Kind.App, Note = "ignored" }));
    }

    [Fact]
    public void The_web_search_names_its_search_engine_under_the_query()
    {
        Assert.Equal("Google", ResultText.Subtitle(Web));
    }

    [Fact]
    public void An_answer_or_a_suggestion_shows_its_note_when_it_has_one()
    {
        var answer = new Result("4", "2+2", Kind.Answer, Tier.None, Note: "Exact");
        Assert.Equal("Exact", ResultText.Subtitle(answer));
        Assert.Null(ResultText.Subtitle(answer with { Note = "" }));
        var scope = new Result("/files", "/files ", Kind.Suggestion, Tier.None, Note: "Files and folders");
        Assert.Equal("Files and folders", ResultText.Subtitle(scope));
    }

    [Fact]
    public void A_file_or_folder_shows_the_folder_it_is_in()
    {
        var report = new Result("Tax Report.pdf", @"C:\Users\dilip\Documents\Taxes\Tax Report.pdf", Kind.File, Tier.NamePrefix);
        Assert.Equal(@"C:\Users\dilip\Documents\Taxes", ResultText.Subtitle(report));
        var taxes = new Result("Taxes", @"C:\Users\dilip\Documents\Taxes", Kind.Folder, Tier.NamePrefix);
        Assert.Equal(@"C:\Users\dilip\Documents", ResultText.Subtitle(taxes));
    }

    [Fact]
    public void A_file_at_the_top_of_a_drive_shows_the_drive()
    {
        var file = new Result("notes.txt", @"D:\notes.txt", Kind.File, Tier.NamePrefix);
        Assert.Equal(@"D:\", ResultText.Subtitle(file));
    }

    private const string UserFolder = @"C:\Users\dilip";

    [Fact]
    public void A_file_is_read_out_with_its_folders_inside_the_user_folder_not_its_path()
    {
        // Narrator would read a path out as "C colon backslash Users backslash…" (#91).
        var report = new Result("Tax Report.pdf", @"C:\Users\dilip\Documents\Taxes\Tax Report.pdf", Kind.File, Tier.NamePrefix);
        Assert.Equal("Tax Report.pdf, in Documents, Taxes, File, 2 of 5", ResultText.Spoken(report, index: 1, count: 5, userFolder: UserFolder));
        Assert.Equal(@"C:\Users\dilip\Documents\Taxes", ResultText.Subtitle(report));
    }

    [Fact]
    public void A_file_at_the_top_of_the_user_folder_is_read_out_as_in_it()
    {
        var report = new Result("Tax Report.pdf", @"C:\Users\dilip\Tax Report.pdf", Kind.File, Tier.NamePrefix);
        Assert.Equal("Tax Report.pdf, in the user folder, File, 2 of 5", ResultText.Spoken(report, index: 1, count: 5, userFolder: UserFolder));
    }

    [Theory]
    [InlineData(@"C:\USERS\DILIP\Documents\a.txt", "in Documents")]
    [InlineData(@"C:\Users\dilipbk\a.txt", "in Users, dilipbk, on drive C")]
    [InlineData(@"D:\Work\Projects\plan.txt", "in Work, Projects, on drive D")]
    [InlineData(@"D:\notes.txt", "on drive D")]
    [InlineData(@"\\server\share\Team\plan.txt", "in share, Team, on server")]
    public void Where_a_file_is_is_read_out_by_its_folders(string path, string? spoken)
    {
        Assert.Equal(spoken, ResultText.SpokenFolder(path, UserFolder));
    }

    [Fact]
    public void A_folder_is_read_out_by_the_folders_it_is_in_too()
    {
        var taxes = new Result("Taxes", @"C:\Users\dilip\Documents\Taxes", Kind.Folder, Tier.NamePrefix);
        Assert.Equal("Taxes, in Documents, Folder, 1 of 1", ResultText.Spoken(taxes, index: 0, count: 1, userFolder: UserFolder));
    }

    [Fact]
    public void Without_a_user_folder_a_file_is_read_out_by_its_drive()
    {
        Assert.Equal("in Users, dilip, on drive C", ResultText.SpokenFolder(@"C:\Users\dilip\Tax Report.pdf", userFolder: null));
    }

    [Fact]
    public void A_row_is_read_out_as_its_name_its_kind_and_where_it_is_in_the_list()
    {
        Assert.Equal("Bluetooth & devices, Settings, 1 of 3", ResultText.Spoken(Bluetooth, index: 0, count: 3));
    }

    [Fact]
    public void The_web_search_is_read_out_with_its_lead_and_its_search_engine()
    {
        Assert.Equal("Search the web for zzqqxx, Google, Web, 1 of 1", ResultText.Spoken(Web, index: 0, count: 1));
    }

    private static readonly Result Answer = new("138", "120 + 15%", Kind.Answer, Tier.None, Note: "Exact");

    [Fact]
    public void With_the_answer_drawn_in_the_field_the_rows_are_counted_without_it()
    {
        // Three Results, the first drawn in the field: two rows, the first of them "1 of 2".
        Assert.Equal(0, ResultText.RowPosition(index: 1, answerInField: true));
        Assert.Equal(1, ResultText.RowPosition(index: 1, answerInField: false));
        Assert.Equal("Bluetooth & devices, Settings, 1 of 2", ResultText.Announcement(Bluetooth, index: 1, results: 3, answerInField: true));
        Assert.Equal("Bluetooth & devices, Settings, 2 of 3", ResultText.Announcement(Bluetooth, index: 1, results: 3, answerInField: false));
    }

    [Fact]
    public void The_answer_drawn_in_the_field_is_read_out_as_after_the_query_not_as_a_row()
    {
        Assert.Equal("138, Exact, Answer, after the Query, Enter copies it", ResultText.SpokenInField(Answer));
        Assert.Equal("138, Answer, after the Query, Enter copies it", ResultText.SpokenInField(Answer with { Note = "" }));
        Assert.Equal(ResultText.SpokenInField(Answer), ResultText.Announcement(Answer, index: 0, results: 3, answerInField: true));
    }

    [Fact]
    public void An_answer_listed_as_a_row_is_read_out_as_a_row()
    {
        Assert.Equal("138, Exact, Answer, 1 of 3", ResultText.Announcement(Answer, index: 0, results: 3, answerInField: false));
    }

    [Fact]
    public void Only_the_selected_row_learning_put_there_shows_how_to_forget_it()
    {
        var picked = Bluetooth with { Forgettable = true };
        Assert.Equal("Ctrl+Shift+Delete Forget", ResultText.ForgetHint);
        Assert.True(ResultText.ShowsForgetHint(picked, selected: true));
        Assert.False(ResultText.ShowsForgetHint(picked, selected: false));
        Assert.False(ResultText.ShowsForgetHint(Bluetooth, selected: true));
    }

    [Fact]
    public void A_past_query_offered_again_shows_how_to_forget_it_too()
    {
        var past = new Result("calc", "calc", Kind.Suggestion, Tier.None, Forgettable: true);
        Assert.True(ResultText.ShowsForgetHint(past, selected: true));
    }

    [Fact]
    public void A_row_learning_put_there_is_read_out_with_how_to_forget_it()
    {
        Assert.Equal("Bluetooth & devices, Settings, 1 of 3, Ctrl+Shift+Delete forgets it",
            ResultText.Spoken(Bluetooth with { Forgettable = true }, index: 0, count: 3));
    }

    private static Result File(string path) => new(path[(path.LastIndexOf('\\') + 1)..], path, Kind.File, Tier.NamePrefix);

    [Fact]
    public void A_files_folder_line_keeps_its_last_folder_apart_so_it_survives_a_cut()
    {
        // As the Mac cuts a path in its middle: the folder that tells two files of one name apart stays (#77).
        Assert.Equal((@"C:\Users\dilip\OneDrive - Company\Documents\Clients\2026\Acme Holdings\Contracts", @"\Signed"),
            ResultText.SubtitleParts(File(@"C:\Users\dilip\OneDrive - Company\Documents\Clients\2026\Acme Holdings\Contracts\Signed\contract.pdf")));
        Assert.Equal((@"\\server\share\Team", @"\Plans"), ResultText.SubtitleParts(File(@"\\server\share\Team\Plans\plan.docx")));
        Assert.Equal((@"C:", @"\Users"), ResultText.SubtitleParts(File(@"C:\Users\notes.txt")));
    }

    [Fact]
    public void A_folder_line_at_a_drives_root_has_nothing_to_keep_apart()
    {
        Assert.Equal((@"D:\", ""), ResultText.SubtitleParts(File(@"D:\notes.txt")));
    }

    [Fact]
    public void A_folders_line_keeps_the_folder_it_is_in_apart_too()
    {
        var taxes = new Result("Taxes", @"C:\Users\dilip\Documents\Taxes", Kind.Folder, Tier.NamePrefix);
        Assert.Equal((@"C:\Users\dilip", @"\Documents"), ResultText.SubtitleParts(taxes));
    }

    [Fact]
    public void Any_other_line_is_cut_at_its_end_and_a_row_with_none_has_no_parts()
    {
        Assert.Equal(("Google", ""), ResultText.SubtitleParts(Web));
        Assert.Null(ResultText.SubtitleParts(Bluetooth));
    }

    [Fact]
    public void The_two_parts_together_are_the_whole_line()
    {
        foreach (var result in new[] { File(@"C:\Users\dilip\Documents\Taxes\report.pdf"), File(@"D:\notes.txt"), File(@"\\server\share\a.txt"), Web })
        {
            var (head, tail) = ResultText.SubtitleParts(result)!.Value;
            Assert.Equal(ResultText.Subtitle(result), head + tail);
        }
    }
}
