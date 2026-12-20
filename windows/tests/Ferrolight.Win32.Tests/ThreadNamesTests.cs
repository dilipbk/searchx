using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>Where a thread started, which the self-check gives for a thread with no name (#219).</summary>
public sealed class ThreadNamesTests
{
    [Fact]
    public void A_thread_started_in_a_module_of_this_process()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Threads' start addresses need Windows.");
        var start = ThreadNames.StartOf(Foreground.CurrentThreadId);
        Assert.NotNull(start);
        Assert.Matches(@"^[^+\\/]+\.(dll|exe)\+0x[0-9a-f]+$", start);
    }

    [Fact]
    public void A_thread_that_is_not_there_has_no_start()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Threads' start addresses need Windows.");
        // Thread IDs are multiples of four, so this one is never in use.
        Assert.Null(ThreadNames.StartOf(1));
    }
}
