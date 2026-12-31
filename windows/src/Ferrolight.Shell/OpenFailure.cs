namespace Ferrolight.Shell;

/// <summary>What is logged when a Result could not be opened, revealed or run (#90).</summary>
public static class OpenFailure
{
    /// <summary>
    /// What opening returns, without asking Windows, for a path that is no longer
    /// there: a value no Win32 error or HRESULT takes, so an error Windows itself
    /// returns, even ERROR_FILE_NOT_FOUND, is never taken for it.
    /// </summary>
    public const int Gone = -1;

    /// <summary>No app opens an address: Windows' own ERROR_NO_ASSOCIATION, whether Windows returns it or was not asked.</summary>
    public const int NoApp = 1155;

    /// <summary>
    /// The line to log when <paramref name="what"/> could not be <paramref name="done"/>,
    /// as <paramref name="error"/> says: <see cref="Gone"/>, a Win32 error, or an
    /// HRESULT (written in hexadecimal); null for 0, when it was done.
    /// </summary>
    public static string? Line(string what, string done, int error) => error switch
    {
        0 => null,
        Gone => $"{what} could not be {done}: it is no longer there.",
        < 0 => $"{what} could not be {done} (error 0x{error:X8}).",
        _ => $"{what} could not be {done} (error {error}).",
    };
}
