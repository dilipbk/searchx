using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.UI.Input.KeyboardAndMouse;

namespace Ferrolight.Win32;

/// <summary>A key the self-check presses.</summary>
public enum Key
{
    Alt,
    Space,
    Escape,
    DownArrow,
    UpArrow,
    Enter,
    Control,
    Shift,
    Delete,
    Tab,
    Backspace,
    Home,
    P,
    Z,
    K,
    C,
    W,
    Digit1,
    Digit3,
}

/// <summary>
/// Keys pressed as a person presses them, through Windows' own input queue, so
/// the self-check goes through the hotkey and the search field as they are
/// used rather than calling past them. Windows hands each to the window in
/// front; when that is one of this thread's own, it sees the key only once the
/// thread handles its messages again.
/// </summary>
public static unsafe class Keyboard
{
    /// <summary>
    /// Raised after keys are sent, with what was sent ("Ctrl down, Enter down,
    /// Enter up", "typed \"abc\""), for the self-check's key trail (#121).
    /// </summary>
    public static event Action<string>? Sent;

    /// <summary>
    /// Called before keys are sent (not before the pointer is nudged), so the
    /// self-check can make sure they go where it means them to (#121).
    /// </summary>
    public static Action? BeforeSending { get; set; }

    /// <summary>The modifiers held now, as Windows has them, whichever window the keys went to.</summary>
    public static Modifiers HeldNow() => Held(key => PInvoke.GetAsyncKeyState((int)key) < 0);

    /// <summary>
    /// The modifiers held as this thread has read them, which Windows brings up to
    /// date only as this thread handles its keys: a key let go while another window
    /// had the keyboard is still down here.
    /// </summary>
    public static Modifiers HeldForThisThread() => Held(key => PInvoke.GetKeyState((int)key) < 0);

    private static Modifiers Held(Func<VIRTUAL_KEY, bool> isDown) =>
        (isDown(VIRTUAL_KEY.VK_CONTROL) ? Modifiers.Control : Modifiers.None)
        | (isDown(VIRTUAL_KEY.VK_SHIFT) ? Modifiers.Shift : Modifiers.None)
        | (isDown(VIRTUAL_KEY.VK_MENU) ? Modifiers.Alt : Modifiers.None)
        | (isDown(VIRTUAL_KEY.VK_LWIN) || isDown(VIRTUAL_KEY.VK_RWIN) ? Modifiers.Windows : Modifiers.None);

    /// <summary>Presses and releases <paramref name="key"/>.</summary>
    public static void Press(Key key) => Send([Virtual(key, up: false), Virtual(key, up: true)]);

    /// <summary>Presses <paramref name="key"/> and keeps it down, as Alt is held for Alt+Space.</summary>
    public static void Hold(Key key) => Send([Virtual(key, up: false)]);

    /// <summary>Lets go of <paramref name="key"/>.</summary>
    public static void Release(Key key) => Send([Virtual(key, up: true)]);

    /// <summary>Types <paramref name="text"/>, one character at a time.</summary>
    public static void Type(string text)
    {
        var inputs = new INPUT[text.Length * 2];
        for (var i = 0; i < text.Length; i++)
        {
            inputs[2 * i] = Unicode(text[i], up: false);
            inputs[2 * i + 1] = Unicode(text[i], up: true);
        }
        Send(inputs);
    }

    /// <summary>Presses and lets go of keys by their virtual-key codes, in order, as one sequence no other input comes between.</summary>
    public static void Send(IReadOnlyList<KeyStroke> strokes)
    {
        var inputs = new INPUT[strokes.Count];
        for (var i = 0; i < strokes.Count; i++)
        {
            inputs[i] = new INPUT { type = INPUT_TYPE.INPUT_KEYBOARD };
            inputs[i].Anonymous.ki = new KEYBDINPUT
            {
                wVk = (VIRTUAL_KEY)strokes[i].VirtualKey,
                // The right Alt and the Windows keys are extended keys: without that, Windows takes the right Alt for the left.
                dwFlags = (strokes[i].Up ? KEYBD_EVENT_FLAGS.KEYEVENTF_KEYUP : 0) | (strokes[i].VirtualKey is 0xA5 or 0x5B or 0x5C ? KEYBD_EVENT_FLAGS.KEYEVENTF_EXTENDEDKEY : 0),
            };
        }
        Send(inputs);
    }

    /// <summary>
    /// Moves the pointer by nothing: input from this process that no app acts on,
    /// after which Windows lets this process bring its own window to the front,
    /// as it lets the app that received the hotkey (--measure, before each time
    /// it shows the panel as the hotkey would).
    /// </summary>
    public static void NudgePointer()
    {
        var input = new INPUT { type = INPUT_TYPE.INPUT_MOUSE };
        input.Anonymous.mi = new MOUSEINPUT { dwFlags = MOUSE_EVENT_FLAGS.MOUSEEVENTF_MOVE };
        Send([input]);
    }

    private static INPUT Virtual(Key key, bool up)
    {
        var code = key switch
        {
            Key.Alt => VIRTUAL_KEY.VK_MENU,
            Key.Space => VIRTUAL_KEY.VK_SPACE,
            Key.Escape => VIRTUAL_KEY.VK_ESCAPE,
            Key.DownArrow => VIRTUAL_KEY.VK_DOWN,
            Key.UpArrow => VIRTUAL_KEY.VK_UP,
            Key.Enter => VIRTUAL_KEY.VK_RETURN,
            Key.Control => VIRTUAL_KEY.VK_CONTROL,
            Key.Shift => VIRTUAL_KEY.VK_SHIFT,
            Key.Delete => VIRTUAL_KEY.VK_DELETE,
            Key.Tab => VIRTUAL_KEY.VK_TAB,
            Key.Backspace => VIRTUAL_KEY.VK_BACK,
            Key.Home => VIRTUAL_KEY.VK_HOME,
            Key.P => VIRTUAL_KEY.VK_P,
            Key.Z => VIRTUAL_KEY.VK_Z,
            Key.K => VIRTUAL_KEY.VK_K,
            Key.C => VIRTUAL_KEY.VK_C,
            Key.W => VIRTUAL_KEY.VK_W,
            Key.Digit1 => VIRTUAL_KEY.VK_1,
            Key.Digit3 => VIRTUAL_KEY.VK_3,
            _ => throw new ArgumentOutOfRangeException(nameof(key)),
        };
        // Delete and Home are on the keyboard's own block, not the number pad's, as a keyboard sends them.
        var flags = (up ? KEYBD_EVENT_FLAGS.KEYEVENTF_KEYUP : 0) | (key is Key.Delete or Key.Home ? KEYBD_EVENT_FLAGS.KEYEVENTF_EXTENDEDKEY : 0);
        var input = new INPUT { type = INPUT_TYPE.INPUT_KEYBOARD };
        input.Anonymous.ki = new KEYBDINPUT { wVk = code, dwFlags = flags };
        return input;
    }

    private static INPUT Unicode(char character, bool up)
    {
        var input = new INPUT { type = INPUT_TYPE.INPUT_KEYBOARD };
        input.Anonymous.ki = new KEYBDINPUT
        {
            wScan = character,
            dwFlags = KEYBD_EVENT_FLAGS.KEYEVENTF_UNICODE | (up ? KEYBD_EVENT_FLAGS.KEYEVENTF_KEYUP : 0),
        };
        return input;
    }

    private static void Send(ReadOnlySpan<INPUT> inputs)
    {
        if (inputs.Length > 0 && inputs[0].type == INPUT_TYPE.INPUT_KEYBOARD)
        {
            BeforeSending?.Invoke();
        }
        var sent = PInvoke.SendInput(inputs, sizeof(INPUT));
        if (sent != inputs.Length)
        {
            throw new InvalidOperationException($"Windows took {sent} of {inputs.Length} key events (error {Marshal.GetLastPInvokeError()}).");
        }
        if (Sent is { } sentTo)
        {
            sentTo(Describe(inputs));
        }
    }

    /// <summary>What <paramref name="inputs"/> are, in words: characters typed, or each key down or up.</summary>
    private static string Describe(ReadOnlySpan<INPUT> inputs)
    {
        var typed = new System.Text.StringBuilder();
        var keys = new List<string>();
        foreach (var input in inputs)
        {
            if (input.type != INPUT_TYPE.INPUT_KEYBOARD)
            {
                keys.Add("the pointer moved by nothing");
                continue;
            }
            var ki = input.Anonymous.ki;
            var up = (ki.dwFlags & KEYBD_EVENT_FLAGS.KEYEVENTF_KEYUP) != 0;
            if ((ki.dwFlags & KEYBD_EVENT_FLAGS.KEYEVENTF_UNICODE) != 0)
            {
                if (!up)
                {
                    typed.Append((char)ki.wScan);
                }
                continue;
            }
            keys.Add($"{KeyName((int)ki.wVk)} {(up ? "up" : "down")}");
        }
        return typed.Length > 0 && keys.Count == 0 ? $"typed \"{typed}\"" : string.Join(", ", keys);
    }

    /// <summary>A key's name, from its virtual-key code, as the self-check's key trail writes it: VK_CONTROL is "Control".</summary>
    public static string KeyName(int virtualKey) => (VIRTUAL_KEY)virtualKey switch
    {
        VIRTUAL_KEY.VK_MENU => "Alt",
        VIRTUAL_KEY.VK_CONTROL => "Control",
        VIRTUAL_KEY.VK_SHIFT => "Shift",
        VIRTUAL_KEY.VK_RETURN => "Enter",
        VIRTUAL_KEY.VK_BACK => "Backspace",
        >= VIRTUAL_KEY.VK_0 and <= VIRTUAL_KEY.VK_9 or >= VIRTUAL_KEY.VK_A and <= VIRTUAL_KEY.VK_Z => ((char)virtualKey).ToString(),
        var key => key.ToString() is ['V', 'K', '_', var first, .. var rest] && char.IsLetter(first)
            ? first + rest.ToLowerInvariant()
            : $"key 0x{virtualKey:X2}",
    };
}
