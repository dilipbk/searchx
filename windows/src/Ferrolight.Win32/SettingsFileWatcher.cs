namespace Ferrolight.Win32;

/// <summary>
/// Calls back, once things have settled, after the settings file changes on
/// disk: written in place, replaced as most text editors save, created or
/// deleted, as the Mac's SettingsFileWatcher does. Other files in its folder
/// changing do not call back. The callback runs on a thread-pool thread.
/// </summary>
public sealed class SettingsFileWatcher : IDisposable
{
    private readonly FileSystemWatcher _watcher;
    private readonly Timer _settle;
    private readonly TimeSpan _delay;
    private volatile bool _disposed;

    /// <summary>
    /// Watches <paramref name="file"/> in the folder it is in, which must exist;
    /// <paramref name="changed"/> runs <paramref name="delay"/> after the last change.
    /// </summary>
    /// <exception cref="ArgumentException">The folder is not there.</exception>
    public SettingsFileWatcher(string file, Action changed, TimeSpan delay)
    {
        _delay = delay;
        _settle = new Timer(_ =>
        {
            if (!_disposed)
            {
                changed();
            }
        });
        var folder = Path.GetDirectoryName(Path.GetFullPath(file))!;
        _watcher = new FileSystemWatcher(folder, Path.GetFileName(file))
        {
            NotifyFilter = NotifyFilters.FileName | NotifyFilters.LastWrite | NotifyFilters.Size | NotifyFilters.CreationTime,
            IncludeSubdirectories = false,
        };
        _watcher.Changed += (_, _) => Changed();
        _watcher.Created += (_, _) => Changed();
        _watcher.Deleted += (_, _) => Changed();
        // Raised when the file is renamed to or from its name, as an editor saving through a file beside it does.
        _watcher.Renamed += (_, _) => Changed();
        // Changes were lost, so the file may have changed.
        _watcher.Error += (_, _) => Changed();
        _watcher.EnableRaisingEvents = true;
    }

    /// <summary>Watches <paramref name="file"/> as above, waiting the Mac's 0.3 s for things to settle.</summary>
    public SettingsFileWatcher(string file, Action changed)
        : this(file, changed, TimeSpan.FromMilliseconds(300))
    {
    }

    private void Changed()
    {
        if (_disposed)
        {
            return;
        }
        try
        {
            // Each change starts the wait again, so a burst calls back once.
            _settle.Change(_delay, Timeout.InfiniteTimeSpan);
        }
        catch (ObjectDisposedException)
        {
            // Disposed meanwhile, on another thread.
        }
    }

    public void Dispose()
    {
        _disposed = true;
        _watcher.Dispose();
        _settle.Dispose();
    }
}
