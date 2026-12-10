using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What is logged when a Result could not be opened, revealed or run: "no longer there" only when it is gone (#90).</summary>
public class OpenFailureTests
{
    private const string File = @"C:\Users\someone\notes.txt";

    [Fact]
    public void Done_logs_nothing()
    {
        Assert.Null(OpenFailure.Line(File, "opened", 0));
    }

    [Fact]
    public void A_path_found_gone_before_Windows_was_asked_is_said_to_be_no_longer_there()
    {
        Assert.Equal($"{File} could not be opened: it is no longer there.", OpenFailure.Line(File, "opened", OpenFailure.Gone));
    }

    [Fact]
    public void An_error_from_Windows_is_logged_as_it_is_even_file_not_found()
    {
        // ERROR_FILE_NOT_FOUND from the shell itself, as for a path too long for it.
        Assert.Equal($"{File} could not be opened (error 2).", OpenFailure.Line(File, "opened", 2));
        Assert.Equal($"{File} could not be revealed in File Explorer (error 0x80070002).", OpenFailure.Line(File, "revealed in File Explorer", unchecked((int)0x80070002)));
    }
}
