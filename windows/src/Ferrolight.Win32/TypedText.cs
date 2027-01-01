using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.UI.Input.KeyboardAndMouse;

namespace Ferrolight.Win32;

/// <summary>
/// What keys type in any app until they are a hotkey (ADR 0020). Windows takes
/// Ctrl+Alt as AltGr, which types a third character on many keyboards: on a German
/// one Ctrl+Alt+Q is "@", and on a Polish one Ctrl+Alt+Z is "ż".
/// </summary>
public static unsafe class TypedText
{
    /// <summary>
    /// The character <paramref name="keys"/>, as settings.toml writes them, type on the
    /// keyboard layout <paramref name="layout"/>, the calling thread's unless given; null
    /// for keys that type nothing. Keys that wait for the next one type their accent.
    /// </summary>
    public static string? By(string keys, nint layout = 0)
    {
        const HOT_KEY_MODIFIERS altGr = HOT_KEY_MODIFIERS.MOD_CONTROL | HOT_KEY_MODIFIERS.MOD_ALT;
        if (HotKeyKeys.Parse(keys) is not HotKeyKeys parsed)
        {
            return null;
        }
        var held = (HOT_KEY_MODIFIERS)parsed.Modifiers;
        // Alt alone opens menus, Ctrl alone is a shortcut and the Windows key is Windows' own: none types.
        if (!held.HasFlag(altGr) || held.HasFlag(HOT_KEY_MODIFIERS.MOD_WIN))
        {
            return null;
        }
        const byte down = 0x80;
        var state = stackalloc byte[256];
        new Span<byte>(state, 256).Clear();
        state[(int)VIRTUAL_KEY.VK_CONTROL] = state[(int)VIRTUAL_KEY.VK_MENU] = down;
        if (held.HasFlag(HOT_KEY_MODIFIERS.MOD_SHIFT))
        {
            state[(int)VIRTUAL_KEY.VK_SHIFT] = down;
        }
        var on = layout == 0 ? PInvoke.GetKeyboardLayout(0) : (HKL)layout;
        var typed = stackalloc char[8];
        // 4: the accents the person is typing in this window are left as they are.
        var length = PInvoke.ToUnicodeEx(
            parsed.VirtualKey, PInvoke.MapVirtualKeyEx(parsed.VirtualKey, MAP_VIRTUAL_KEY_TYPE.MAPVK_VK_TO_VSC, on), state, typed, 8, 4, on);
        // Below 0 for an accent that waits for its letter, which is then the one character given.
        var text = new string(typed, 0, length < 0 ? 1 : length);
        return text.Length == 0 || char.IsControl(text[0]) ? null : text;
    }
}
