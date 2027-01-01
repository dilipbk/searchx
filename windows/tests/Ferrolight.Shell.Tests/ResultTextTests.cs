using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What a Result says beyond its name, and what Narrator reads out for it, as on the Mac.</summary>
public class ResultTextTests
{
    private static readonly Result Bluetooth = new("Bluetooth & devices", "ms-settings:bluetooth", Kind.Settings, Tier.NamePrefix);
    private static readonly Result Web = new("zzqqxx", "https://www.google.com/search?q=zzqqxx", Kind.WebSearch, Tier.None, Lead: "Search the web for", Note: "Google");

    [Fact]
    public void An_items_keyword_comes_before_the_line_under_its_name()
    {
        var paint = new Result("Paint", "paint", Kind.App, Tier.ExactName, Keyword: "ps");
        Assert.Equal("ps · App", ResultText.Subtitle(paint));
        Assert.Equal("ps · Settings", ResultText.Subtitle(Bluetooth with { Keyword = "ps" }));
        Assert.Equal("Paint, ps · App, 1 of 2", ResultText.Spoken(paint, 0, 2));
        var file = new Result("a.txt", @"C:\Users\dilip\Documents\Taxes\a.txt", Kind.File, Tier.ExactName, Keyword: "tax");
        Assert.Equal((@"tax · Documents", @"\Taxes"), ResultText.SubtitleParts(file, userFolder: UserFolder));
        Assert.Equal("a.txt, tax, in Documents, Taxes, File, 1 of 2", ResultText.Spoken(file, 0, 2, userFolder: UserFolder));
    }

    [Theory]
    [InlineData(Kind.App)]
    [InlineData(Kind.File)]
    public void A_notice_that_names_an_item_says_why_it_is_not_there_and_has_no_icon(Kind kind)
    {
        var gone = new Result("a.txt was not found", @"C:\Users\dilip\a.txt", kind, Tier.None, Note: "It was moved", IsChoosable: false);
        Assert.True(ResultText.NamesGoneItem(gone));
        Assert.Equal("It was moved", ResultText.Subtitle(gone, userFolder: UserFolder));
        Assert.StartsWith("a.txt was not found, It was moved, ", ResultText.Spoken(gone, 0, 1, userFolder: UserFolder));
        Assert.Null(IconKey.For(gone, new HashSet<string>()));
    }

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
    public void A_quicklink_shows_its_words_after_its_name_and_its_site_under_it()
    {
        var google = new Result("Google", "https://www.google.com/search?q=rust%20tauri", Kind.Quicklink, Tier.None, Note: "google.com", Words: "rust tauri");

        Assert.Equal("Google  rust tauri", ResultText.Title(google));
        Assert.Equal("google.com", ResultText.Subtitle(google));
        Assert.Equal("Google  rust tauri, google.com, Quicklink, 1 of 3", ResultText.Spoken(google, 0, 3));
    }

    [Fact]
    public void A_snippet_shows_its_keyword_and_the_start_of_its_text()
    {
        var address = new Result("Address", "Address", Kind.Snippet, Tier.None, Note: "12 Example Street Kathmandu", Keyword: "addr");

        Assert.Equal("addr · 12 Example Street Kathmandu", ResultText.Subtitle(address));
        Assert.Equal("12 Example Street Kathmandu", ResultText.Subtitle(address with { Keyword = "" }));
        Assert.Equal("Address, addr · 12 Example Street Kathmandu, Snippet, 1 of 3", ResultText.Spoken(address, 0, 3));
    }

    [Fact]
    public void No_snippets_yet_says_where_to_add_one()
    {
        var none = new Result("No Snippets yet", "", Kind.Snippet, Tier.None, Note: "Add one in Settings", IsChoosable: false);

        Assert.Equal("Add one in Settings", ResultText.Subtitle(none));
        Assert.False(ResultText.NamesGoneItem(none));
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
        Assert.Equal(@"Documents\Taxes", ResultText.Subtitle(report, userFolder: UserFolder));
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

    [Fact]
    public void Inside_the_user_folder_the_line_starts_after_it()
    {
        // ADR 0010: "Documents\Taxes", not "C:\Users\dilip\Documents\Taxes".
        var report = new Result("Tax Report.pdf", @"C:\Users\dilip\Documents\Taxes\Tax Report.pdf", Kind.File, Tier.NamePrefix);
        Assert.Equal(@"Documents\Taxes", ResultText.Subtitle(report, userFolder: UserFolder));
        var taxes = new Result("Taxes", @"C:\Users\dilip\Documents\Taxes", Kind.Folder, Tier.NamePrefix);
        Assert.Equal("Documents", ResultText.Subtitle(taxes, userFolder: UserFolder));
    }

    [Theory]
    [InlineData(@"C:\USERS\DILIP\Documents\a.txt", "Documents")]
    [InlineData(@"C:\Users\dilip\Documents\a.txt", "Documents")]
    public void The_user_folder_is_matched_whatever_its_case_or_a_trailing_backslash(string path, string line)
    {
        Assert.Equal(line, ResultText.Subtitle(File(path), userFolder: UserFolder));
        Assert.Equal(line, ResultText.Subtitle(File(path), userFolder: UserFolder + "\\"));
    }

    [Theory]
    // Outside it: the whole folder line, a drive's root, another computer's share.
    [InlineData(@"D:\Work\Projects\plan.txt", @"D:\Work\Projects")]
    [InlineData(@"D:\notes.txt", @"D:\")]
    [InlineData(@"\\server\share\Team\plan.txt", @"\\server\share\Team")]
    // Another person's folder that only starts with the same letters is outside it.
    [InlineData(@"C:\Users\dilipbk\Documents\a.txt", @"C:\Users\dilipbk\Documents")]
    // What is at the top of the user folder is not inside a folder of it: the user folder is named whole.
    [InlineData(@"C:\Users\dilip\notes.txt", @"C:\Users\dilip")]
    [InlineData(@"C:\Users\dilip\Documents", @"C:\Users\dilip")]
    public void Outside_the_user_folder_the_whole_path_is_shown(string path, string line)
    {
        Assert.Equal(line, ResultText.Subtitle(File(path), userFolder: UserFolder));
    }

    [Fact]
    public void Without_a_user_folder_the_whole_path_is_shown()
    {
        Assert.Equal(@"C:\Users\dilip\Documents", ResultText.Subtitle(File(@"C:\Users\dilip\Documents\a.txt"), userFolder: null));
        Assert.Equal(@"C:\Users\dilip\Documents", ResultText.Subtitle(File(@"C:\Users\dilip\Documents\a.txt"), userFolder: ""));
    }

    [Fact]
    public void A_line_inside_the_user_folder_keeps_its_last_folder_apart_too()
    {
        Assert.Equal((@"Documents\Clients", @"\Signed"),
            ResultText.SubtitleParts(File(@"C:\Users\dilip\Documents\Clients\Signed\contract.pdf"), userFolder: UserFolder));
        Assert.Equal(("Documents", ""), ResultText.SubtitleParts(File(@"C:\Users\dilip\Documents\a.txt"), userFolder: UserFolder));
    }

    [Fact]
    public void Narrator_reads_where_a_file_is_and_its_kind_though_neither_is_drawn_as_a_path_or_a_chip()
    {
        // The kind chip is no longer drawn (ADR 0010); Narrator still reads the Kind, and the folders, not the path.
        var report = File(@"C:\Users\dilip\Documents\Taxes\report.pdf");
        var spoken = ResultText.Spoken(report, index: 0, count: 1, userFolder: UserFolder);
        Assert.Equal("report.pdf, in Documents, Taxes, File, 1 of 1", spoken);
        Assert.DoesNotContain(@"\", spoken);
    }

    [Fact]
    public void The_two_parts_together_are_the_whole_line_inside_the_user_folder_too()
    {
        foreach (var path in new[] { @"C:\Users\dilip\Documents\Taxes\report.pdf", @"C:\Users\dilip\a.txt", @"D:\x\y.txt" })
        {
            var (head, tail) = ResultText.SubtitleParts(File(path), userFolder: UserFolder)!.Value;
            Assert.Equal(ResultText.Subtitle(File(path), userFolder: UserFolder), head + tail);
        }
    }
}
