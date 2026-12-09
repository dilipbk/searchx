using Ferrolight.Boundary;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.Shell;

/// <summary>What reading the clipboard history's key came to.</summary>
public enum KeyRead
{
    Found,
    /// <summary>No key is kept yet.</summary>
    Missing,
    /// <summary>A key is kept but could not be read, as when Windows no longer unprotects it for this person.</summary>
    Unreadable,
}

/// <summary>Where the clipboard history's key is kept: on Windows, protected with DPAPI for the person, in Ferrolight's data folder.</summary>
public interface IClipboardKeyStore
{
    /// <summary>Reads the key into <paramref name="key"/>, which the caller wipes.</summary>
    KeyRead TryRead(out byte[] key);

    /// <summary>Keeps <paramref name="key"/> in place of any kept before; false if it could not.</summary>
    bool Save(ReadOnlySpan<byte> key);
}

/// <summary>Whether the clipboard history opened.</summary>
public enum ClipboardOpeningState
{
    Opened,
    /// <summary>What was kept could not be read with the key, so it was erased and an empty history opened.</summary>
    StartedOver,
    /// <summary>Not opened, and nothing erased: the problem says why.</summary>
    Unavailable,
}

/// <summary>What opening the clipboard history came to, and when it did not open, why, in a sentence for the menu.</summary>
public sealed record ClipboardOpening(ClipboardOpeningState State, string? Problem = null);

/// <summary>
/// Opens the clipboard history with the key kept for it, as the Mac's
/// ClipboardHistory: the first time, a key is made and kept; a history the key
/// no longer opens, because the key was lost or the history is damaged, is
/// erased and started over, since nothing could ever read it again; a key that
/// is kept but cannot be read leaves the history alone, so it opens once the
/// key can be read again. Opening reads the history, so call it off the
/// interface's thread.
/// </summary>
public static class ClipboardHistoryOpener
{
    public const string KeyUnreadable = "Its key could not be read";
    public const string KeyNotSaved = "Its key could not be saved";
    public const string FolderFailed = "Its folder could not be read or written";

    /// <summary>The line the notification-area menu shows while the history did not open: "Clipboard history is unavailable. Its key could not be read."</summary>
    public static string UnavailableLine(string problem) => $"Clipboard history is unavailable. {problem}.";

    /// <summary>
    /// Opens the history in <paramref name="folder"/> with the key in
    /// <paramref name="keys"/>, making one with <paramref name="newKey"/> and
    /// keeping it when there is none. Every copy of the key held here is wiped.
    /// </summary>
    public static ClipboardOpening Open(CoreLibrary core, string folder, IClipboardKeyStore keys, Func<byte[]> newKey)
    {
        byte[] key = [];
        try
        {
            var read = keys.TryRead(out key);
            if (read == KeyRead.Unreadable)
            {
                return new(ClipboardOpeningState.Unavailable, KeyUnreadable);
            }
            if (read == KeyRead.Missing || key.Length != CoreLibrary.ClipboardKeyLength)
            {
                Array.Clear(key);
                key = newKey();
                // Opened with a key that is not kept, the history would be erased next time.
                if (!keys.Save(key))
                {
                    return new(ClipboardOpeningState.Unavailable, KeyNotSaved);
                }
            }
            switch (core.OpenClipboard(folder, key))
            {
                case OpenClipboardOutcome.Opened:
                    return new(ClipboardOpeningState.Opened);
                case OpenClipboardOutcome.WrongKey or OpenClipboardOutcome.Damaged:
                    return core.EraseClipboard(folder) && core.OpenClipboard(folder, key) == OpenClipboardOutcome.Opened
                        ? new(ClipboardOpeningState.StartedOver)
                        : new(ClipboardOpeningState.Unavailable, FolderFailed);
                default:
                    return new(ClipboardOpeningState.Unavailable, FolderFailed);
            }
        }
        finally
        {
            Array.Clear(key);
        }
    }
}
