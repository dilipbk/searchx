using System.Runtime.InteropServices;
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

    /// <summary>
    /// Where thread <paramref name="id"/> of this process started, as its module
    /// and the offset in it, such as "ntdll.dll+0x2a3b0" for one of Windows' own
    /// pools: what an unnamed thread is, when it has no name (#219). Null if it
    /// could not be read.
    /// </summary>
    public static string? StartOf(uint id)
    {
        var thread = PInvoke.OpenThread(THREAD_ACCESS_RIGHTS.THREAD_QUERY_INFORMATION, false, id);
        if (thread.IsNull)
        {
            return null;
        }
        try
        {
            nint start;
            if (NtQueryInformationThread((nint)thread, ThreadQuerySetWin32StartAddress, &start, (uint)sizeof(nint), null) != 0 || start == 0)
            {
                return null;
            }
            nint module;
            if (GetModuleHandleExW(FromAddress | UnchangedRefcount, start, &module) == 0)
            {
                return $"0x{start:x}";
            }
            var path = stackalloc char[260];
            var length = GetModuleFileNameW(module, path, 260);
            var name = length == 0 ? "?" : Path.GetFileName(new string(path, 0, (int)length));
            return $"{name}+0x{start - module:x}";
        }
        finally
        {
            PInvoke.CloseHandle(thread);
        }
    }

    private const int ThreadQuerySetWin32StartAddress = 9;
    private const uint FromAddress = 0x4;
    private const uint UnchangedRefcount = 0x2;

    [DllImport("ntdll.dll", ExactSpelling = true)]
    private static extern int NtQueryInformationThread(nint thread, int informationClass, nint* information, uint length, uint* returned);

    [DllImport("kernel32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern int GetModuleHandleExW(uint flags, nint address, nint* module);

    [DllImport("kernel32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern uint GetModuleFileNameW(nint module, char* name, uint size);
}
