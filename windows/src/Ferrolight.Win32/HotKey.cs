using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Input.KeyboardAndMouse;

namespace Ferrolight.Win32;

/// <summary>
/// A hotkey, as general.hotkey, clipboard.hotkey, windows.hotkey, a Quicklink or another Item in the settings names it, registered with
/// Windows for a window (ADR 0008): never caught with a keyboard hook, so if
/// another app holds the keys, registering fails and the app says so instead of
/// taking them.
/// </summary>
public static class HotKey
{
    /// <summary>The id the hotkey's WM_HOTKEY carries in wParam.</summary>
    public const int Id = 1;

    /// <summary>The id the clipboard history's hotkey's WM_HOTKEY carries in wParam.</summary>
    public const int ClipboardId = 3;

    /// <summary>The id the open windows' hotkey's WM_HOTKEY carries in wParam.</summary>
    public const int WindowsId = 4;

    /// <summary>The id keys are tried on to see whether another app holds them, never kept.</summary>
    private const int TryId = 2;

    /// <summary>The first of the ids the hotkeys of Quicklinks and other Items carry, one after the other (ADR 0020).</summary>
    public const int FirstItemId = 5;

    /// <summary>Registers <paramref name="keys"/>, as settings.toml writes them, as the hotkey <paramref name="id"/> for the window <paramref name="hwnd"/>, created on this thread, or for this thread itself when it is 0.</summary>
    public static HotKeyStatus Register(nint hwnd, string keys, int id = Id)
    {
        if (HotKeyKeys.Parse(keys) is not HotKeyKeys parsed)
        {
            return HotKeyStatus.Unreadable(keys);
        }
        return PInvoke.RegisterHotKey((HWND)hwnd, id, (HOT_KEY_MODIFIERS)parsed.Modifiers, parsed.VirtualKey)
            ? HotKeyStatus.RegisteredAs(keys)
            : HotKeyStatus.FromError(Marshal.GetLastPInvokeError(), keys);
    }

    public static void Unregister(nint hwnd, int id = Id) => PInvoke.UnregisterHotKey((HWND)hwnd, id);

    /// <summary>
    /// Whether no other app holds <paramref name="keys"/>: they are registered for
    /// <paramref name="hwnd"/> on an id of their own and let go at once, so first-run
    /// setup can offer only keys that work. Keys this app holds itself, on its own
    /// hotkey's id, count as taken.
    /// </summary>
    public static bool IsFree(nint hwnd, string keys)
    {
        if (HotKeyKeys.Parse(keys) is not HotKeyKeys parsed
            || !PInvoke.RegisterHotKey((HWND)hwnd, TryId, (HOT_KEY_MODIFIERS)parsed.Modifiers, parsed.VirtualKey))
        {
            return false;
        }
        PInvoke.UnregisterHotKey((HWND)hwnd, TryId);
        return true;
    }
}
