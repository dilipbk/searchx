using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>
/// The self-check's key trail (#121): each key it sent and each key the panel
/// read, stamped with when, so a check that fails can say what became of its
/// keys. Only the newest <c>capacity</c> are kept. Added to from any thread.
/// </summary>
public sealed class KeyTrail(int capacity)
{
    private readonly Queue<string> _lines = new();
    private readonly Lock _lock = new();
    private int _leftOut;

    /// <summary>Adds <paramref name="what"/>, which happened <paramref name="at"/> into the run.</summary>
    public void Add(TimeSpan at, string what)
    {
        var line = string.Create(CultureInfo.InvariantCulture, $"{at.TotalSeconds:0.000} s  {what}");
        lock (_lock)
        {
            _lines.Enqueue(line);
            if (_lines.Count > capacity)
            {
                _lines.Dequeue();
                _leftOut++;
            }
        }
    }

    /// <summary>What was added since the last call, oldest first, after a line counting any left out.</summary>
    public IReadOnlyList<string> TakeNew()
    {
        lock (_lock)
        {
            var taken = new List<string>(_lines.Count + 1);
            if (_leftOut > 0)
            {
                taken.Add($"({_leftOut} earlier left out)");
            }
            taken.AddRange(_lines);
            _lines.Clear();
            _leftOut = 0;
            return taken;
        }
    }
}
