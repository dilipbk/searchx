using System.Text;
using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Which answer may be drawn in the search field after the Query, and whether it fits there, as on the Mac.</summary>
public class InlineAnswerTests
{
    private static Result Answer(string shown, string query, string note = "", string lead = "", string? copied = null) =>
        new(shown, query, Kind.Answer, Tier.None, lead, note, Copied: copied ?? shown);

    private static readonly Result App = new("Calculator", @"C:\Windows\System32\calc.exe", Kind.App, Tier.NamePrefix);

    [Fact]
    public void An_instant_answer_first_may_be_drawn_in_the_field()
    {
        var answer = Answer("138", "120 + 15%");

        Assert.Same(answer, InlineAnswer.Candidate([answer, App], "120 + 15%"));
    }

    [Fact]
    public void Nothing_else_first_is_drawn_in_the_field()
    {
        Assert.Null(InlineAnswer.Candidate([App, Answer("138", "120 + 15%")], "calc"));
        Assert.Null(InlineAnswer.Candidate([], "calc"));
    }

    [Fact]
    public void A_recalled_calculation_stays_a_row_with_its_query_before_it()
    {
        Assert.Null(InlineAnswer.Candidate([Answer("2", "1 + 1", lead: "1 + 1 =")], "="));
    }

    [Fact]
    public void A_notice_with_nothing_to_copy_stays_a_row()
    {
        Assert.Null(InlineAnswer.Candidate([Answer("No calculations yet", "=", note: "Press Return on an answer to keep it here", copied: "")], "="));
    }

    [Fact]
    public void An_answer_warning_of_an_old_exchange_rate_stays_a_row_where_its_note_is_read_in_full()
    {
        var old = Answer("14,699.13 NPR", "100 usd to npr", note: "Rate for NPR from 25 Nov 2026, older than the others · Frankfurter");

        Assert.Null(InlineAnswer.Candidate([old], "100 usd to npr"));
    }

    [Fact]
    public void The_words_that_warn_of_an_old_rate_are_the_ones_the_core_writes()
    {
        var folder = Path.Combine(Path.GetTempPath(), $"ferrolight-old-rate-{Guid.NewGuid():N}");
        try
        {
            using var core = new Boundary.Core();
            Assert.True(core.SetDataDirectory(folder));
            var today = DateTime.UtcNow.Date;
            var response = $"[{{\"date\":\"{today:yyyy-MM-dd}\",\"base\":\"EUR\",\"quote\":\"USD\",\"rate\":1.0885}},"
                + $"{{\"date\":\"{today.AddDays(-8):yyyy-MM-dd}\",\"base\":\"EUR\",\"quote\":\"NPR\",\"rate\":160.0}}]";
            Assert.True(core.AcceptExchangeRates(Encoding.UTF8.GetBytes(response)));

            var answer = core.Search("100 usd to npr", 10)[0];

            Assert.Equal(Kind.Answer, answer.Kind);
            Assert.Contains(InlineAnswer.OldRateWarning, answer.Note);
            Assert.Null(InlineAnswer.Candidate([answer], "100 usd to npr"));
        }
        finally
        {
            if (Directory.Exists(folder))
            {
                Directory.Delete(folder, recursive: true);
            }
        }
    }

    [Fact]
    public void Nothing_is_drawn_after_an_empty_query()
    {
        Assert.Null(InlineAnswer.Candidate([Answer("138", "")], ""));
    }

    [Fact]
    public void The_answer_is_written_after_a_gap_and_an_equals_sign()
    {
        Assert.Equal("  = 138", InlineAnswer.Shown(Answer("138", "120 + 15%")));
    }

    [Theory]
    [InlineData(100, 200, 600, true)]
    // Room is kept before the field's right edge.
    [InlineData(100, 495, 600, false)]
    [InlineData(100, 500 - InlineAnswer.EndPadding, 600, true)]
    public void An_answer_fits_when_it_ends_clear_of_the_fields_right_edge(double queryEnd, double answerWidth, double fieldWidth, bool fits)
    {
        Assert.Equal(fits, InlineAnswer.Fits(queryEnd, answerWidth, fieldWidth));
    }

    [Theory]
    [InlineData(300, 100, 600, true)]
    // Kept clear of the answer by a gap.
    [InlineData(300, 300 - InlineAnswer.NoteGap, 600, true)]
    [InlineData(300, 300 - InlineAnswer.NoteGap + 1, 600, false)]
    public void A_note_is_drawn_at_the_right_only_when_it_is_clear_of_the_answer(double answerEnd, double noteWidth, double fieldWidth, bool fits)
    {
        Assert.Equal(fits, InlineAnswer.NoteFits(answerEnd, noteWidth, fieldWidth));
    }

    [Fact]
    public void An_answer_in_the_field_takes_no_row()
    {
        Assert.Equal(1, InlineAnswer.Rows(2, inField: true));
        Assert.Equal(2, InlineAnswer.Rows(2, inField: false));
        Assert.Equal(0, InlineAnswer.Rows(1, inField: true));
    }
}
