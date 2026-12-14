using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The self-check's watch over a question that holds the interface's thread
/// until it is answered, such as "Forget what Ferrolight learned…": it answers
/// it once it shows, closes it, as Cancel, when it shows late or the answer
/// does not take, and gives up, so the self-check fails at once, when the
/// question has not gone away well before CI's six-minute limit.
/// </summary>
public class QuestionWatchTests
{
    private static readonly nint Question = 42;

    private static TimeSpan S(double seconds) => TimeSpan.FromSeconds(seconds);

    [Fact]
    public void A_question_that_shows_is_answered_once_past_its_fade_in()
    {
        var watch = new QuestionWatch();
        Assert.Equal(QuestionStep.Wait, watch.Next(S(0.1), null, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(0.3), Question, returned: false));
        Assert.Equal(QuestionStep.Answer, watch.Next(S(0.8), Question, returned: false));
        Assert.Equal(Question, watch.Handle);
        Assert.Equal(QuestionStep.Wait, watch.Next(S(0.9), Question, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(1.0), null, returned: false));
        Assert.False(watch.Finished);
        Assert.Equal(QuestionStep.Wait, watch.Next(S(1.1), null, returned: true));
        Assert.True(watch.Finished);
        Assert.True(watch.Seen);
        Assert.True(watch.Answered);
        Assert.False(watch.GaveUp);
        Assert.Contains("answered", watch.Account);
    }

    [Fact]
    public void Returning_right_after_the_answer_counts_as_answered_even_unseen_going()
    {
        // Answered between two looks: the held thread returns before the watch sees it gone.
        var watch = new QuestionWatch();
        watch.Next(S(0.1), Question, returned: false);
        Assert.Equal(QuestionStep.Answer, watch.Next(S(0.6), Question, returned: false));
        watch.Next(S(0.7), null, returned: true);
        Assert.True(watch.Finished);
        Assert.True(watch.Answered);
        Assert.Contains("went away", watch.Account);
    }

    [Fact]
    public void Returning_after_closing_is_not_answered()
    {
        var watch = new QuestionWatch();
        watch.Next(S(0.1), Question, returned: false);
        watch.Next(S(0.6), Question, returned: false);
        Assert.Equal(QuestionStep.Close, watch.Next(S(2.7), Question, returned: false));
        watch.Next(S(2.8), null, returned: true);
        Assert.False(watch.Answered);
        Assert.Contains("closed 1 time, it went away", watch.Account);
    }

    [Fact]
    public void It_is_answered_only_once()
    {
        var watch = new QuestionWatch();
        watch.Next(S(0.1), Question, returned: false);
        Assert.Equal(QuestionStep.Answer, watch.Next(S(0.6), Question, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(0.7), Question, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(1.5), Question, returned: false));
    }

    [Fact]
    public void An_answer_that_does_not_take_is_followed_by_closing_it_until_it_goes()
    {
        var watch = new QuestionWatch();
        watch.Next(S(0.1), Question, returned: false);
        Assert.Equal(QuestionStep.Answer, watch.Next(S(0.6), Question, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(2.5), Question, returned: false));
        Assert.Equal(QuestionStep.Close, watch.Next(S(2.7), Question, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(3.0), Question, returned: false));
        Assert.Equal(QuestionStep.Close, watch.Next(S(3.8), Question, returned: false));
        Assert.Equal(QuestionStep.Wait, watch.Next(S(3.9), null, returned: false));
        watch.Next(S(4.0), null, returned: true);
        Assert.True(watch.Finished);
        Assert.True(watch.Seen);
        Assert.False(watch.Answered);
        Assert.False(watch.GaveUp);
        Assert.Contains("closed", watch.Account);
        Assert.Contains("Cancel", watch.Account);
    }

    [Fact]
    public void A_question_that_shows_late_is_closed_at_once_and_counts_as_not_seen()
    {
        var watch = new QuestionWatch();
        Assert.Equal(QuestionStep.Wait, watch.Next(S(4.9), null, returned: false));
        Assert.Equal(QuestionStep.Close, watch.Next(S(6.0), Question, returned: false));
        Assert.Equal(Question, watch.Handle);
        watch.Next(S(6.2), null, returned: true);
        Assert.True(watch.Finished);
        Assert.False(watch.Seen);
        Assert.False(watch.Answered);
        Assert.Contains("6.0 s", watch.Account);
    }

    [Fact]
    public void A_question_that_never_shows_is_given_up_on_well_before_six_minutes()
    {
        var watch = new QuestionWatch();
        Assert.Equal(QuestionStep.Wait, watch.Next(S(14.9), null, returned: false));
        Assert.False(watch.Finished);
        Assert.Equal(QuestionStep.Wait, watch.Next(S(15.1), null, returned: false));
        Assert.True(watch.Finished);
        Assert.True(watch.GaveUp);
        Assert.False(watch.Seen);
        Assert.Contains("was not seen", watch.Account);
        Assert.Contains("did not return", watch.Account);
    }

    [Fact]
    public void A_question_that_will_not_close_is_given_up_on()
    {
        var watch = new QuestionWatch();
        watch.Next(S(0.1), Question, returned: false);
        watch.Next(S(0.6), Question, returned: false);
        for (var at = 2.7; at < 15; at += 0.1)
        {
            watch.Next(S(at), Question, returned: false);
        }
        Assert.False(watch.Finished);
        watch.Next(S(15.1), Question, returned: false);
        Assert.True(watch.Finished);
        Assert.True(watch.GaveUp);
        Assert.True(watch.Seen);
        Assert.False(watch.Answered);
        Assert.Contains("still open", watch.Account);
    }

    [Fact]
    public void Gone_after_closing_is_not_answered()
    {
        var watch = new QuestionWatch();
        watch.Next(S(0.1), Question, returned: false);
        watch.Next(S(0.6), Question, returned: false);
        Assert.Equal(QuestionStep.Close, watch.Next(S(2.7), Question, returned: false));
        watch.Next(S(2.8), null, returned: true);
        Assert.False(watch.Answered);
    }

    [Fact]
    public void Returning_ends_the_watch_whatever_was_seen()
    {
        var watch = new QuestionWatch();
        watch.Next(S(0.2), null, returned: true);
        Assert.True(watch.Finished);
        Assert.False(watch.Seen);
        Assert.False(watch.GaveUp);
        Assert.Contains("was not seen", watch.Account);
    }

    [Fact]
    public void Once_finished_it_asks_for_nothing_more()
    {
        var watch = new QuestionWatch();
        watch.Next(S(15.1), null, returned: false);
        Assert.Equal(QuestionStep.Wait, watch.Next(S(16), Question, returned: false));
        Assert.Equal(nint.Zero, watch.Handle);
    }
}
