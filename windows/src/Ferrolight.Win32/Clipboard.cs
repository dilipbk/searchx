using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Memory;
using Windows.Win32.System.Ole;

namespace Ferrolight.Win32;

/// <summary>Plain text on the clipboard: an answer copied with Enter, as the Mac copies it.</summary>
public static unsafe class Clipboard
{
    /// <summary>
    /// Puts <paramref name="text"/> on the clipboard as plain text, in place of
    /// what was there, for <paramref name="owner"/>'s window. Another app can hold
    /// the clipboard for a moment, so it is asked a few times. False if it could
    /// not be.
    /// </summary>
    public static bool CopyText(nint owner, string text)
    {
        if (!Open(owner))
        {
            return false;
        }
        try
        {
            if (!PInvoke.EmptyClipboard())
            {
                return false;
            }
            var bytes = (nuint)((text.Length + 1) * sizeof(char));
            var memory = PInvoke.GlobalAlloc(GLOBAL_ALLOC_FLAGS.GMEM_MOVEABLE, bytes);
            if (memory.IsNull)
            {
                return false;
            }
            var target = (char*)PInvoke.GlobalLock(memory);
            if (target == null)
            {
                PInvoke.GlobalFree(memory);
                return false;
            }
            text.AsSpan().CopyTo(new Span<char>(target, text.Length));
            target[text.Length] = '\0';
            PInvoke.GlobalUnlock(memory);
            // Once set, the memory is the clipboard's.
            if (PInvoke.SetClipboardData((uint)CLIPBOARD_FORMAT.CF_UNICODETEXT, (HANDLE)memory.Value).IsNull)
            {
                PInvoke.GlobalFree(memory);
                return false;
            }
            return true;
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
                return new string(text);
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

    private static bool Open(nint owner)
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
