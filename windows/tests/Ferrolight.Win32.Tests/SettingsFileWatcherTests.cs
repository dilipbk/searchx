using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// Following the settings file on disk, as the Mac's SettingsFileWatcher does:
/// a change made in a text editor is acted on once things settle, however the
/// editor saves; other files in its folder are not followed.
/// </summary>
public sealed class SettingsFileWatcherTests : IDisposable
{
    private static readonly TimeSpan Settle = TimeSpan.FromMilliseconds(100);
    private static readonly TimeSpan Limit = TimeSpan.FromSeconds(5);

    private readonly TempFolder _folder = new("settings-watcher");
    private int _changes;

    public SettingsFileWatcherTests() => File.WriteAllText(SettingsFile, "[privacy]\ndownload_exchange_rates = true\n");

    private string SettingsFile => _folder.At("settings.toml");

    public void Dispose() => _folder.Dispose();

    private SettingsFileWatcher Watch() => new(SettingsFile, () => Interlocked.Increment(ref _changes), Settle);

    private int Changes => Volatile.Read(ref _changes);

    [Fact]
    public void A_burst_of_writes_is_followed_once_things_settle()
    {
        using var watcher = Watch();

        for (var write = 0; write < 3; write++)
        {
            File.AppendAllText(SettingsFile, "# edited\n");
        }

        Assert.True(Wait.Until(() => Changes > 0, Limit), "the change was not followed");
        Thread.Sleep(Settle * 5);
        Assert.Equal(1, Changes);
    }

    [Fact]
    public void A_file_replaced_as_most_editors_save_is_followed()
    {
        using var watcher = Watch();

        var saved = _folder.At("settings.toml.tmp");
        File.WriteAllText(saved, "[privacy]\ndownload_exchange_rates = false\n");
        File.Move(saved, SettingsFile, overwrite: true);

        Assert.True(Wait.Until(() => Changes > 0, Limit), "the replaced file was not followed");
    }

    [Fact]
    public void A_file_deleted_is_followed()
    {
        using var watcher = Watch();

        File.Delete(SettingsFile);

        Assert.True(Wait.Until(() => Changes > 0, Limit), "the deleted file was not followed");
    }

    [Fact]
    public void Other_files_in_its_folder_are_not_followed()
    {
        using var watcher = Watch();

        File.WriteAllText(_folder.At("index.bin"), "not the settings");
        Thread.Sleep(Settle * 10);

        Assert.Equal(0, Changes);
    }

    [Fact]
    public void Nothing_is_followed_once_it_is_disposed()
    {
        Watch().Dispose();

        File.AppendAllText(SettingsFile, "# edited\n");
        Thread.Sleep(Settle * 10);

        Assert.Equal(0, Changes);
    }
}
