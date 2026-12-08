using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Which answer is drawn in the search field after the Query, as the core marks it, and whether it fits there, as on the Mac.</summary>
public sealed class InlineAnswerTests : IDisposable
{
    private readonly TempFolder _data = new("inline-answer");

    public void Dispose() => _data.Dispose();

    private static Result Answer(string shown, string query, bool mayShowInField = true) =>
        new(shown, query, Kind.Answer, Tier.None, Copied: shown, MayShowInField: mayShowInField);

    private static readonly Result App = new("Calculator", @"C:\Windows\System32\calc.exe", Kind.App, Tier.NamePrefix);

    [Fact]
    public void An_answer_first_that_the_core_marks_for_the_field_is_drawn_there()
    {
        var answer = Answer("138", "120 + 15%");

        Assert.Same(answer, InlineAnswer.Candidate([answer, App], "120 + 15%"));
    }

    [Fact]
    public void An_answer_the_core_keeps_as_a_row_is_not_drawn_in_the_field()
    {
        Assert.Null(InlineAnswer.Candidate([Answer("138", "120 + 15%", mayShowInField: false)], "120 + 15%"));
    }

    [Fact]
    public void Nothing_else_first_is_drawn_in_the_field()
    {
        Assert.Null(InlineAnswer.Candidate([App, Answer("138", "120 + 15%")], "calc"));
        Assert.Null(InlineAnswer.Candidate([], "calc"));
    }

    [Fact]
    public void Nothing_is_drawn_after_an_empty_query()
    {
        Assert.Null(InlineAnswer.Candidate([Answer("138", "")], ""));
    }

    [Fact]
    public void The_core_marks_a_calculations_answer_for_the_field()
    {
        using var core = new Boundary.Core();

        var results = core.Search("120 + 15%", 10);

        Assert.Same(results[0], InlineAnswer.Candidate(results, "120 + 15%"));
    }

    [Fact]
    public void The_core_keeps_an_answer_at_an_old_exchange_rate_as_a_row_where_its_note_is_read_in_full()
    {
        using var core = new Boundary.Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.True(core.AcceptExchangeRates(SampleExchangeRates.Body(("USD", 1.0885, 0), ("NPR", 160.0, 8))));

        var results = core.Search("100 usd to npr", 10);

        Assert.Equal(Kind.Answer, results[0].Kind);
        Assert.Null(InlineAnswer.Candidate(results, "100 usd to npr"));
    }

    [Fact]
    public void The_core_keeps_a_recalled_calculation_as_a_row_with_its_query_before_it()
    {
        using var core = new Boundary.Core();
        Assert.True(core.SetDataDirectory(_data.Path));
        Assert.True(core.RecordCalculation("1 + 1", "2"));

        var results = core.Search("=", 10);

        Assert.Equal("2", results[0].Name);
        Assert.Null(InlineAnswer.Candidate(results, "="));
    }

    [Fact]
    public void The_core_keeps_the_notice_with_nothing_to_copy_as_a_row()
    {
        using var core = new Boundary.Core();
        Assert.True(core.SetDataDirectory(_data.Path));

        var results = core.Search("=", 10);

        Assert.Equal("No calculations yet", results[0].Name);
        Assert.Null(InlineAnswer.Candidate(results, "="));
    }

    [Fact]
    public void The_answer_is_written_after_an_equals_sign()
    {
        Assert.Equal("= 138", InlineAnswer.Shown(Answer("138", "120 + 15%")));
    }

    [Fact]
    public void The_query_and_the_answer_are_kept_apart_by_a_gap_of_two_spaces()
    {
        Assert.Equal("  ", InlineAnswer.QueryGap);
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
