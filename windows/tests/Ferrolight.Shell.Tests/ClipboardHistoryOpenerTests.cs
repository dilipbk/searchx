using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Opening the clipboard history with the key kept for it, over a real core, as
/// the Mac's ClipboardHistory: a key is made the first time, a history its key
/// no longer opens is started over, and a key that cannot be read leaves the
/// history alone.
/// </summary>
public sealed class ClipboardHistoryOpenerTests : IDisposable
{
    private readonly TempFolder _data = new("opener");
    private readonly FakeKeys _keys = new();
    private byte _nextKey = 1;

    public void Dispose() => _data.Dispose();

    private byte[] NewKey() => Enumerable.Repeat(_nextKey++, Core.ClipboardKeyLength).ToArray();

    private ClipboardOpening Open(Core core) => ClipboardHistoryOpener.Open(core, _data.Path, _keys, NewKey);

    private static void Record(Core core, string text) =>
        Assert.Equal(RecordClipboardOutcome.Added, core.RecordClipboard(new Copied(ContentKind.Text) { Text = text, CopiedAt = DateTimeOffset.UtcNow }, out _));

    private static string First(Core core) => core.Search("/clipboard ", 5)[0].Name;

    [Fact]
    public void The_first_time_a_key_is_made_and_kept()
    {
        using var core = new Core();

        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.Opened, opening.State);
        Assert.Null(opening.Problem);
        Assert.NotNull(_keys.Kept);
        Assert.Equal(Core.ClipboardKeyLength, _keys.Kept.Length);
        Record(core, "kept");
    }

    [Fact]
    public void Later_the_kept_key_opens_what_was_kept()
    {
        using (var first = new Core())
        {
            Open(first);
            Record(first, "from before");
        }

        using var core = new Core();
        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.Opened, opening.State);
        Assert.Equal("from before", First(core));
        Assert.Equal(2, _nextKey);
    }

    [Fact]
    public void A_lost_key_starts_the_history_over_with_a_new_one()
    {
        using (var first = new Core())
        {
            Open(first);
            Record(first, "unreadable now");
        }
        _keys.Kept = null;

        using var core = new Core();
        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.StartedOver, opening.State);
        Assert.Equal("Nothing copied yet", First(core));
        Assert.Equal(Enumerable.Repeat((byte)2, Core.ClipboardKeyLength), _keys.Kept);
    }

    [Fact]
    public void A_damaged_history_is_started_over()
    {
        File.WriteAllText(Path.Combine(_data.Path, "clipboard-history.sqlite"), "this is not a database");
        using var core = new Core();

        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.StartedOver, opening.State);
        Record(core, "after starting over");
    }

    [Fact]
    public void A_key_that_cannot_be_read_leaves_the_history_alone()
    {
        using (var first = new Core())
        {
            Open(first);
            Record(first, "still there");
        }
        _keys.Unreadable = true;

        using var core = new Core();
        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.Unavailable, opening.State);
        Assert.Equal("Its key could not be read", opening.Problem);
        Assert.Equal("Clipboard history is off", First(core));
        _keys.Unreadable = false;
        Assert.Equal(ClipboardOpeningState.Opened, Open(core).State);
        Assert.Equal("still there", First(core));
    }

    [Fact]
    public void A_key_that_cannot_be_kept_opens_nothing()
    {
        // A history opened with a key that is then lost would be erased next time.
        _keys.Unsaveable = true;
        using var core = new Core();

        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.Unavailable, opening.State);
        Assert.Equal("Its key could not be saved", opening.Problem);
        Assert.Equal("Clipboard history is off", First(core));
    }

    [Fact]
    public void A_folder_that_cannot_be_written_is_said()
    {
        var file = Path.Combine(_data.Path, "a-file");
        File.WriteAllText(file, "");
        using var core = new Core();

        var opening = ClipboardHistoryOpener.Open(core, Path.Combine(file, "inside"), _keys, NewKey);

        Assert.Equal(ClipboardOpeningState.Unavailable, opening.State);
        Assert.Equal("Its folder could not be read or written", opening.Problem);
    }

    [Fact]
    public void A_kept_key_of_the_wrong_length_is_replaced()
    {
        _keys.Kept = [1, 2, 3];
        using var core = new Core();

        var opening = Open(core);

        Assert.Equal(ClipboardOpeningState.Opened, opening.State);
        Assert.Equal(Core.ClipboardKeyLength, _keys.Kept!.Length);
    }

    [Fact]
    public void The_unavailable_line_says_why()
    {
        Assert.Equal("Clipboard history is unavailable. Its key could not be read.",
            ClipboardHistoryOpener.UnavailableLine("Its key could not be read"));
    }

    /// <summary>A key store in memory that can be made to fail.</summary>
    private sealed class FakeKeys : IClipboardKeyStore
    {
        public byte[]? Kept { get; set; }
        public bool Unreadable { get; set; }
        public bool Unsaveable { get; set; }

        public KeyRead TryRead(out byte[] key)
        {
            key = Kept?.ToArray() ?? [];
            return Unreadable ? KeyRead.Unreadable : Kept is null ? KeyRead.Missing : KeyRead.Found;
        }

        public bool Save(ReadOnlySpan<byte> key)
        {
            if (Unsaveable)
            {
                return false;
            }
            Kept = key.ToArray();
            return true;
        }
    }
}
