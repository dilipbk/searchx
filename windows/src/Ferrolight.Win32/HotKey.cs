using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Input.KeyboardAndMouse;

namespace Ferrolight.Win32;

/// <summary>
/// Alt+Space, registered with Windows for a window (ADR 0008): never caught with
/// a keyboard hook, so if another app holds the keys, registering fails and the
/// app says so instead of taking them.
/// </summary>
public static class HotKey
{
    /// <summary>The id the hotkey's WM_HOTKEY carries in wParam.</summary>
    public const int Id = 1;

    private const uint Space = 0x20;

    /// <summary>Registers Alt+Space for the window <paramref name="hwnd"/>, created on this thread.</summary>
    public static HotKeyStatus Register(nint hwnd) =>
        PInvoke.RegisterHotKey((HWND)hwnd, Id, HOT_KEY_MODIFIERS.MOD_ALT | HOT_KEY_MODIFIERS.MOD_NOREPEAT, Space)
            ? HotKeyStatus.Registered
            : HotKeyStatus.FromError(Marshal.GetLastPInvokeError());

    public static void Unregister(nint hwnd) => PInvoke.UnregisterHotKey((HWND)hwnd, Id);
}
