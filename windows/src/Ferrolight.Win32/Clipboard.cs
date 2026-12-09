using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Memory;
using Windows.Win32.System.Ole;

namespace Ferrolight.Win32;

/// <summary>What putting text on the clipboard came to, and if it failed, at which step.</summary>
public enum CopyOutcome
{
    /// <summary>The text is on the clipboard.</summary>
    Copied,
    /// <summary>The clipboard could not be opened: another app held it each time it was asked.</summary>
    HeldByAnotherApp,
    /// <summary>What was on the clipboard could not be cleared to make room.</summary>
    NotEmptied,
    /// <summary>Windows had no memory to give for the text.</summary>
    OutOfMemory,
    /// <summary>Windows did not take the text onto the clipboard.</summary>
    NotTaken,
}

/// <summary>Plain text on the clipboard: an answer copied with Enter, as the Mac copies it.</summary>
public static unsafe class Clipboard
{
    /// <summary>
    /// Puts <paramref name="text"/> on the clipboard as plain text, in place of
    /// what was there, for <paramref name="owner"/>'s window. Another app can hold
    /// the clipboard for a moment, so it is asked a few times. Says why, if it
    /// could not be.
    /// </summary>
    public static CopyOutcome CopyText(nint owner, string text)
    {
        if (!Open(owner))
        {
            return CopyOutcome.HeldByAnotherApp;
        }
        try
        {
            if (!PInvoke.EmptyClipboard())
            {
                return CopyOutcome.NotEmptied;
            }
            var bytes = (nuint)((text.Length + 1) * sizeof(char));
            var memory = PInvoke.GlobalAlloc(GLOBAL_ALLOC_FLAGS.GMEM_MOVEABLE, bytes);
            if (memory.IsNull)
            {
                return CopyOutcome.OutOfMemory;
            }
            var target = (char*)PInvoke.GlobalLock(memory);
            if (target == null)
            {
                PInvoke.GlobalFree(memory);
                return CopyOutcome.OutOfMemory;
            }
            text.AsSpan().CopyTo(new Span<char>(target, text.Length));
            target[text.Length] = '\0';
            PInvoke.GlobalUnlock(memory);
            // Once set, the memory is the clipboard's.
            if (PInvoke.SetClipboardData((uint)CLIPBOARD_FORMAT.CF_UNICODETEXT, (HANDLE)memory.Value).IsNull)
            {
                PInvoke.GlobalFree(memory);
                return CopyOutcome.NotTaken;
            }
            return CopyOutcome.Copied;
        }
        finally
        {
            PInvoke.CloseClipboard();
        }
    }

    /// <summary>The plain text on the clipboard, or null when it holds none or could not be opened.</summary>
    public static string? ReadText(nint owner)
    {
        if (!PInvoke.IsClipboardFormatAvailable((uint)CLIPBOARD_FORMAT.CF_UNICODETEXT) || !Open(owner))
        {
            return null;
        }
        try
        {
            var data = PInvoke.GetClipboardData((uint)CLIPBOARD_FORMAT.CF_UNICODETEXT);
            if (data.IsNull)
            {
                return null;
            }
            var memory = (HGLOBAL)data.Value;
            var text = (char*)PInvoke.GlobalLock(memory);
            if (text == null)
            {
                return null;
            }
            try
            {
                // Read no further than the memory holding it, in case another app left out the NUL.
                var characters = checked((int)(PInvoke.GlobalSize(memory) / sizeof(char)));
                return TextIn(new ReadOnlySpan<char>(text, characters));
            }
            finally
            {
                PInvoke.GlobalUnlock(memory);
            }
        }
        finally
        {
            PInvoke.CloseClipboard();
        }
    }

    /// <summary>
    /// The text in the clipboard's <paramref name="memory"/>: up to its first NUL,
    /// or all of it if it has none.
    /// </summary>
    public static string TextIn(ReadOnlySpan<char> memory)
    {
        var end = memory.IndexOf('\0');
        return new string(end < 0 ? memory : memory[..end]);
    }

    /// <summary>Opens the clipboard, asking up to 10 times 10 ms apart while another app holds it.</summary>
    internal static bool Open(nint owner)
    {
        for (var tries = 0; tries < 10; tries++)
        {
            if (PInvoke.OpenClipboard((HWND)owner))
            {
                return true;
            }
            Thread.Sleep(10);
        }
        return false;
    }
}
