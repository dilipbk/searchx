using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Whether the Completion is drawn after the text in the search field, and Tab may type it.</summary>
public class InlineCompletionTests
{
    [Fact]
    public void The_completion_is_wanted_while_the_caret_ends_the_text_and_nothing_is_selected()
    {
        Assert.True(InlineCompletion.Wanted("minal", answerInField: false, caret: 3, selected: 0, textLength: 3, composing: false));
    }

    [Fact]
    public void No_completion_is_wanted_when_there_is_none()
    {
        Assert.False(InlineCompletion.Wanted("", answerInField: false, caret: 3, selected: 0, textLength: 3, composing: false));
    }

    [Fact]
    public void An_answer_drawn_in_the_field_comes_before_any_completion()
    {
        Assert.False(InlineCompletion.Wanted("minal", answerInField: true, caret: 3, selected: 0, textLength: 3, composing: false));
    }

    [Theory]
    [InlineData(1, 0)] // the caret inside the text
    [InlineData(0, 3)] // all of it selected, as when the panel is shown again
    [InlineData(2, 1)] // the last letter selected
    public void No_completion_is_wanted_unless_the_caret_is_after_the_last_letter_with_nothing_selected(int caret, int selected)
    {
        Assert.False(InlineCompletion.Wanted("minal", answerInField: false, caret, selected, textLength: 3, composing: false));
    }

    [Fact]
    public void No_completion_is_wanted_while_an_input_method_is_composing()
    {
        Assert.False(InlineCompletion.Wanted("minal", answerInField: false, caret: 3, selected: 0, textLength: 3, composing: true));
    }

    [Fact]
    public void A_completion_fits_when_it_ends_clear_of_the_room_after_the_text()
    {
        Assert.True(InlineCompletion.Fits(textEnd: 100, completionWidth: 50, roomEnd: 100 + 50 + InlineAnswer.EndPadding));
        Assert.False(InlineCompletion.Fits(textEnd: 100, completionWidth: 50, roomEnd: 100 + 50 + InlineAnswer.EndPadding - 1));
    }
}
