using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>What <see cref="QuestionWatch"/> asks to be done now to the question it watches.</summary>
public enum QuestionStep
{
    /// <summary>Nothing yet: look again a moment later.</summary>
    Wait,

    /// <summary>Answer the question in <see cref="QuestionWatch.Handle"/>, as the check means to.</summary>
    Answer,

    /// <summary>Close the question in <see cref="QuestionWatch.Handle"/>, as its close button would: Cancel.</summary>
    Close,
}

/// <summary>
/// The self-check's watch, from another thread, over a question that holds the
/// interface's thread until it is answered, such as the one "Forget what
/// Ferrolight learned…" asks. Told each moment whether the question is open and
/// whether the thread it holds has returned, it answers the question once past
/// its fade-in, closes it, as Cancel, when it showed late or the answer did not
/// take, and keeps closing it until it goes. Should the thread still not have
/// returned after <see cref="GiveUpAfter"/>, it gives up, for the self-check to
/// fail at once rather than wait for CI's six-minute limit: something else in
/// front on the runner can keep the question from being found or answered.
/// </summary>
public sealed class QuestionWatch
{
    /// <summary>How soon the question must show to count as asked.</summary>
    public TimeSpan FindWithin { get; init; } = TimeSpan.FromSeconds(5);

    /// <summary>How long after it shows it is answered: past the dialog's fade-in.</summary>
    public TimeSpan Settle { get; init; } = TimeSpan.FromMilliseconds(400);

    /// <summary>How soon after it is answered it must go away to count as answered.</summary>
    public TimeSpan AnswerWithin { get; init; } = TimeSpan.FromSeconds(2);

    /// <summary>How often it is closed again while it stays open.</summary>
    public TimeSpan CloseEvery { get; init; } = TimeSpan.FromSeconds(1);

    /// <summary>How long the held thread may take to return before the watch gives up.</summary>
    public TimeSpan GiveUpAfter { get; init; } = TimeSpan.FromSeconds(15);

    private TimeSpan? _seenAt;
    private TimeSpan? _answeredAt;
    private TimeSpan? _goneAt;
    private TimeSpan? _closedAt;
    private TimeSpan _last;
    private int _closings;

    /// <summary>The question's window, once it has shown; zero before.</summary>
    public nint Handle { get; private set; }

    /// <summary>Whether the held thread returned, or the watch gave up: it asks for nothing more.</summary>
    public bool Finished { get; private set; }

    /// <summary>Whether the held thread had still not returned after <see cref="GiveUpAfter"/>.</summary>
    public bool GaveUp { get; private set; }

    /// <summary>Whether the question showed within <see cref="FindWithin"/>.</summary>
    public bool Seen => _seenAt <= FindWithin;

    /// <summary>Whether the question went away once answered, before it was ever closed.</summary>
    public bool Answered => _answeredAt is not null && _goneAt is not null && _closings == 0;

    /// <summary>
    /// What to do at <paramref name="elapsed"/> since the question was about to
    /// be asked, given the question's window if it is open now, <paramref name="open"/>,
    /// and whether the thread it holds has returned.
    /// </summary>
    public QuestionStep Next(TimeSpan elapsed, nint? open, bool returned)
    {
        if (Finished)
        {
            return QuestionStep.Wait;
        }
        _last = elapsed;
        if (returned)
        {
            // The question holds the thread until it goes, so it has gone, if
            // perhaps between two looks.
            if (_seenAt is not null)
            {
                _goneAt ??= elapsed;
            }
            Finished = true;
            return QuestionStep.Wait;
        }
        if (open is not { } window || window == nint.Zero)
        {
            if (_seenAt is not null)
            {
                _goneAt ??= elapsed;
            }
            return GiveUpIfDue(elapsed);
        }

        Handle = window;
        _goneAt = null;
        _seenAt ??= elapsed;
        if (elapsed > GiveUpAfter)
        {
            return GiveUpIfDue(elapsed);
        }
        // Shown too late to count as asked: closed at once, so the thread it holds returns.
        var dueToClose = !Seen
            || (_answeredAt is { } answered && elapsed - answered > AnswerWithin);
        if (dueToClose)
        {
            if (_closedAt is { } closed && elapsed - closed < CloseEvery)
            {
                return QuestionStep.Wait;
            }
            _closedAt = elapsed;
            _closings++;
            return QuestionStep.Close;
        }
        if (_answeredAt is null && elapsed - _seenAt >= Settle)
        {
            _answeredAt = elapsed;
            return QuestionStep.Answer;
        }
        return QuestionStep.Wait;
    }

    private QuestionStep GiveUpIfDue(TimeSpan elapsed)
    {
        if (elapsed > GiveUpAfter)
        {
            Finished = true;
            GaveUp = true;
        }
        return QuestionStep.Wait;
    }

    /// <summary>What happened to the question, for the self-check's report.</summary>
    public string Account
    {
        get
        {
            var parts = new List<string>();
            if (_seenAt is not { } seenAt)
            {
                parts.Add(Say($"the question was not seen in {_last.TotalSeconds:0.0} s"));
            }
            else
            {
                parts.Add(Seen
                    ? Say($"the question showed after {seenAt.TotalSeconds:0.0} s")
                    : Say($"the question showed only after {seenAt.TotalSeconds:0.0} s, later than the {FindWithin.TotalSeconds:0} s allowed, so it was closed, as Cancel"));
                if (_answeredAt is { } answeredAt)
                {
                    parts.Add(Answered
                        ? Say($"answered at {answeredAt.TotalSeconds:0.0} s, it went away")
                        : Say($"answered at {answeredAt.TotalSeconds:0.0} s, it was still open {AnswerWithin.TotalSeconds:0} s later, so it was closed, as Cancel"));
                }
                if (_closings > 0)
                {
                    parts.Add(_goneAt is null
                        ? Say($"it was still open after being closed {_closings} {(_closings == 1 ? "time" : "times")}")
                        : Say($"closed {_closings} {(_closings == 1 ? "time" : "times")}, it went away"));
                }
            }
            if (GaveUp)
            {
                parts.Add(Say($"what asked it did not return in {GiveUpAfter.TotalSeconds:0} s"));
            }
            return string.Join("; ", parts);
        }
    }

    private static string Say(FormattableString text) => text.ToString(CultureInfo.InvariantCulture);
}
