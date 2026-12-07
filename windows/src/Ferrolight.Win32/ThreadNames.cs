using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Threading;

namespace Ferrolight.Win32;

/// <summary>The names threads were given, which the core's threads carry too, for the self-check's account of which ran.</summary>
public static unsafe class ThreadNames
{
    /// <summary>The name of thread <paramref name="id"/> of this process, or null if it has none.</summary>
    public static string? Of(uint id)
    {
        var thread = PInvoke.OpenThread(THREAD_ACCESS_RIGHTS.THREAD_QUERY_LIMITED_INFORMATION, false, id);
        if (thread.IsNull)
        {
            return null;
        }
        try
        {
            PWSTR name;
            if (PInvoke.GetThreadDescription(thread, &name).Failed)
            {
                return null;
            }
            try
            {
                var text = name.ToString();
                return string.IsNullOrEmpty(text) ? null : text;
            }
            finally
            {
                PInvoke.LocalFree((HLOCAL)(nint)name.Value);
            }
        }
        finally
        {
            PInvoke.CloseHandle(thread);
        }
    }
}
