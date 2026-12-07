using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// How the self-check's report names the process whose window is in front,
/// so a window that takes the keys says whose it is.
/// </summary>
public class KeyboardFocusTests
{
    [Fact]
    public void A_window_of_Ferrolight_itself_is_said_to_be_its_own()
    {
        Assert.Equal("this process", KeyboardFocus.ProcessName((uint)Environment.ProcessId));
    }

    [Fact]
    public void Another_process_is_named_with_its_number()
    {
        using var parent = System.Diagnostics.Process.GetCurrentProcess();
        // The test's own process stands in for another one here: its name, then its number.
        Assert.Equal($"{parent.ProcessName} ({parent.Id})", KeyboardFocus.ProcessName((uint)parent.Id, self: 0));
    }

    [Fact]
    public void A_window_that_has_closed_is_said_to_be_of_a_process_that_has_ended()
    {
        // Windows gives process 0 for a window that is no longer there; the Idle process it numbers so owns no window.
        Assert.Equal("a process that has ended", KeyboardFocus.ProcessName(0));
    }

    [Fact]
    public void A_process_that_has_ended_is_named_by_its_number_alone()
    {
        // No process has this number: Windows' are multiples of 4, and Linux's stop far below it.
        Assert.Equal($"process {int.MaxValue}", KeyboardFocus.ProcessName(int.MaxValue));
    }
}
