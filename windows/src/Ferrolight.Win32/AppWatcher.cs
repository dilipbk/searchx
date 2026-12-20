using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Storage.FileSystem;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// Reads Start's app list on a thread of its own, at once and again whenever
/// apps are installed or removed, handing each reading to a callback on that
/// thread. It watches the per-user and all-users Start menu folders, where
/// desktop apps put their shortcuts, and is told by <see cref="Signal"/> when a
/// Store app was installed or removed. A burst of changes is read a second
/// after the last, then again 5, 15 and 45 seconds after it, as Windows lists a
/// shortcut added or removed on its own schedule (#121). Between readings the
/// thread is blocked in a wait, so it uses no processor.
/// </summary>
public sealed unsafe class AppWatcher : IDisposable
{
    /// <summary>
    /// After a change, how long until each reading of the list, in milliseconds:
    /// the first after the last change of a burst, each other after the reading
    /// before. The shell catalogues a new shortcut on its own schedule, which on
    /// the ARM64 runner took longer than the 5 s this once waited (#121), so the
    /// first readings after a change can come before Start's list has it.
    /// </summary>
    public static readonly long[] RereadDelays = [1000, 4000, 10_000, 30_000];

    private readonly Action<List<ShellApp>> _listed;
    private readonly Action<Exception> _failed;
    private readonly string[] _folders;
    private readonly AutoResetEvent _signal = new(false);
    private readonly ManualResetEvent _stop = new(false);
    private readonly Thread _thread;
    private int _readings;
    private long _quietAt;
    private long _lastReadAt;

    /// <summary>
    /// Watches <paramref name="folders"/> (subfolders too) and calls
    /// <paramref name="listed"/> with each reading of the list, or
    /// <paramref name="failed"/> when one could not be made.
    /// </summary>
    public AppWatcher(IEnumerable<string> folders, Action<List<ShellApp>> listed, Action<Exception> failed)
    {
        _folders = folders.Where(Directory.Exists).ToArray();
        _listed = listed;
        _failed = failed;
        _thread = new Thread(Run) { IsBackground = true, Name = "Ferrolight apps" };
        // The shell's objects need a single-threaded apartment.
        _thread.SetApartmentState(ApartmentState.STA);
    }

    /// <summary>The Start menu folders desktop apps put their shortcuts in: the person's own, and every user's.</summary>
    public static string[] StartMenuFolders =>
    [
        Environment.GetFolderPath(Environment.SpecialFolder.Programs),
        Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms),
    ];

    /// <summary>Where Store apps keep each installed package's data, one folder per package: watched when Windows cannot report package changes.</summary>
    public static string PackagesFolder =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Packages");

    /// <summary>The folders actually watched (those that exist).</summary>
    public IReadOnlyList<string> Folders => _folders;

    /// <summary>The Windows ID of the apps thread, once started, to tell its processor time apart.</summary>
    public uint ThreadId { get; private set; }

    /// <summary>What last woke the thread to read the list again: a Start menu folder, or the signal for Store apps.</summary>
    public string? LastChange { get; private set; }

    /// <summary>How many times the list has been read.</summary>
    public int Readings => Volatile.Read(ref _readings);

    /// <summary>When the list was last read, in <see cref="Environment.TickCount64"/>'s milliseconds; zero before the first reading.</summary>
    public long LastReadAt => Volatile.Read(ref _lastReadAt);

    /// <summary>How long until the last reading due after a change, if nothing else changes; zero when none is pending.</summary>
    public TimeSpan QuietIn => TimeSpan.FromMilliseconds(Math.Max(0, Volatile.Read(ref _quietAt) - Environment.TickCount64));

    public void Start() => _thread.Start();

    /// <summary>Something changed that the folders do not show, such as a Store app installed: the list is read again once things settle. Any thread.</summary>
    public void Signal() => _signal.Set();

    public void Dispose()
    {
        _stop.Set();
        if (_thread.IsAlive)
        {
            _thread.Join(TimeSpan.FromSeconds(2));
        }
    }

    private void Run()
    {
        ThreadId = PInvoke.GetCurrentThreadId();
        var changes = new List<FindCloseChangeNotificationSafeHandle>();
        var watched = new List<string>();
        try
        {
            foreach (var folder in _folders)
            {
                var change = PInvoke.FindFirstChangeNotification(folder, true,
                    FILE_NOTIFY_CHANGE.FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE.FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE.FILE_NOTIFY_CHANGE_LAST_WRITE);
                if (!change.IsInvalid)
                {
                    changes.Add(change);
                    watched.Add(folder);
                }
            }
            // The stop signal first, so it wins over a change arriving at the same time.
            var handles = new HANDLE[2 + changes.Count];
            handles[0] = (HANDLE)_stop.SafeWaitHandle.DangerousGetHandle();
            handles[1] = (HANDLE)_signal.SafeWaitHandle.DangerousGetHandle();
            for (var i = 0; i < changes.Count; i++)
            {
                handles[2 + i] = (HANDLE)changes[i].DangerousGetHandle();
            }

            ReadList();
            var schedule = new RereadSchedule(RereadDelays);
            while (true)
            {
                Volatile.Write(ref _quietAt, schedule.QuietAt ?? 0);
                var due = schedule.WaitFor(Environment.TickCount64);
                var wait = due is long ms ? (uint)ms : PInvoke.INFINITE;
                var woken = (uint)PInvoke.MsgWaitForMultipleObjectsEx(handles, wait,
                    QUEUE_STATUS_FLAGS.QS_ALLINPUT, MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS.MWMO_INPUTAVAILABLE);
                if (woken == (uint)WAIT_EVENT.WAIT_OBJECT_0)
                {
                    return;
                }
                if (woken == (uint)WAIT_EVENT.WAIT_OBJECT_0 + 1)
                {
                    LastChange = "a Store app";
                    schedule.Changed(Environment.TickCount64);
                }
                else if (woken >= (uint)WAIT_EVENT.WAIT_OBJECT_0 + 2 && woken < (uint)WAIT_EVENT.WAIT_OBJECT_0 + handles.Length)
                {
                    PInvoke.FindNextChangeNotification(changes[(int)woken - 2]);
                    LastChange = watched[(int)woken - 2];
                    schedule.Changed(Environment.TickCount64);
                }
                else if (woken == (uint)WAIT_EVENT.WAIT_OBJECT_0 + handles.Length)
                {
                    // A message for this thread: the shell's objects may post some.
                    while (PInvoke.PeekMessage(out var message, HWND.Null, 0, 0, PEEK_MESSAGE_REMOVE_TYPE.PM_REMOVE))
                    {
                        PInvoke.TranslateMessage(message);
                        PInvoke.DispatchMessage(message);
                    }
                }
                else if (woken == (uint)WAIT_EVENT.WAIT_FAILED)
                {
                    throw new InvalidOperationException($"Waiting for app changes failed (error {System.Runtime.InteropServices.Marshal.GetLastPInvokeError()}).");
                }
                if (schedule.TakeDue(Environment.TickCount64))
                {
                    ReadList();
                }
            }
        }
        catch (Exception exception)
        {
            _failed(exception);
        }
        finally
        {
            foreach (var change in changes)
            {
                change.Dispose();
            }
        }
    }

    private void ReadList()
    {
        try
        {
            var apps = AppsFolder.Read();
            Volatile.Write(ref _lastReadAt, Environment.TickCount64);
            Interlocked.Increment(ref _readings);
            _listed(apps);
        }
        catch (Exception exception)
        {
            _failed(exception);
        }
    }
}
