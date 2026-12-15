using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// A file type's icon, from the system's own lists of icons, drawn as it is
/// whichever threads of this process draw icons at the same time: the lists are
/// the process's, shared by every thread that asks Windows for an icon.
/// </summary>
public class TypeIconTests
{
    // Types no other test draws, so each is first added to this process's lists here, by every thread at once.
    private static readonly string[] Types = [".bat", ".cmd", ".dll", ".msi", ".ttf", ".cpl", ".reg", ".inf", ".sys", ".scr", ".msc", ".vbs"];

    // 32 and 48 pixels are drawn from two different lists.
    private static readonly int[] Sizes = [32, 48];

    private const int Threads = 8;

    [Fact]
    public void Types_drawn_on_many_threads_at_once_are_drawn_as_when_drawn_alone()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Real icons need Windows.");
        var drawn = new IconImage?[Threads][];
        var failures = new Exception?[Threads];
        using var start = new Barrier(Threads);
        var threads = Enumerable.Range(0, Threads).Select(which => new Thread(() =>
        {
            try
            {
                start.SignalAndWait();
                // Each thread starts at another type, so every type is asked for by several at once.
                drawn[which] = [.. Enumerable.Range(0, Types.Length * Sizes.Length).Select(n => Draw((n + which * 3) % (Types.Length * Sizes.Length)))];
            }
            catch (Exception failure)
            {
                failures[which] = failure;
            }
        })
        { IsBackground = true }).ToArray();
        foreach (var thread in threads)
        {
            thread.SetApartmentState(ApartmentState.STA);
            thread.Start();
        }
        foreach (var thread in threads)
        {
            Assert.True(thread.Join(TimeSpan.FromMinutes(1)), "Drawing types on many threads did not end in a minute.");
        }
        Assert.All(failures, failure => Assert.Null(failure));
        var alone = Wait.OnSta(() => Enumerable.Range(0, Types.Length * Sizes.Length).Select(Draw).ToArray());

        // Every difference is told at once, with how many pixels differ, so a failure shows how the drawings differ.
        var differences = new List<string>();
        for (var n = 0; n < alone.Length; n++)
        {
            Assert.NotNull(alone[n]);
            for (var which = 0; which < Threads; which++)
            {
                var other = drawn[which]![(n + Types.Length * Sizes.Length - which * 3) % (Types.Length * Sizes.Length)];
                if (other is null || !other.Bgra.SequenceEqual(alone[n]!.Bgra))
                {
                    differences.Add($"{Types[n / Sizes.Length]} at {Sizes[n % Sizes.Length]} pixels on thread {which}: {Differing(alone[n]!, other)}");
                }
            }
        }
        Assert.True(differences.Count == 0, string.Join(Environment.NewLine, differences));
    }

    /// <summary>The <paramref name="n"/>th of every type at every size, by type first.</summary>
    private static IconImage? Draw(int n) => Icons.Load(IconKey.FileType(Types[n / Sizes.Length]), Sizes[n % Sizes.Length]);

    private static string Differing(IconImage alone, IconImage? other)
    {
        if (other is null)
        {
            return "none drawn";
        }
        if (other.Bgra.Length != alone.Bgra.Length)
        {
            return $"{other.Width} by {other.Height} pixels, not {alone.Width} by {alone.Height}";
        }
        var pixels = Enumerable.Range(0, alone.Bgra.Length / 4).Count(p => !alone.Bgra.AsSpan(p * 4, 4).SequenceEqual(other.Bgra.AsSpan(p * 4, 4)));
        var opaque = Enumerable.Range(0, other.Bgra.Length / 4).Count(p => other.Bgra[p * 4 + 3] != 0);
        return $"{pixels} pixels differ; {opaque} not clear, against {Enumerable.Range(0, alone.Bgra.Length / 4).Count(p => alone.Bgra[p * 4 + 3] != 0)} alone";
    }
}
