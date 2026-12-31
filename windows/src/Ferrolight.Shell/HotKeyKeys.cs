namespace Ferrolight.Shell;

/// <summary>
/// A hotkey as RegisterHotKey takes it: its MOD_ flags, MOD_NOREPEAT always among
/// them so holding the keys toggles the panel once, and its virtual key. Read
/// from the text settings.toml holds, which the core writes one way on Windows
/// ("Win+Ctrl+Alt+Shift+K"); and keys pressed while one is recorded are written
/// as such text for the core, which decides whether they can be used (ADR 0004).
/// </summary>
public readonly record struct HotKeyKeys(uint Modifiers, uint VirtualKey)
{
    private const uint ModAlt = 0x1, ModControl = 0x2, ModShift = 0x4, ModWin = 0x8, ModNoRepeat = 0x4000;
    private const int Space = 0x20, Escape = 0x1B, Digit0 = 0x30, Digit9 = 0x39, LetterA = 0x41, LetterZ = 0x5A,
        NumPad0 = 0x60, NumPad9 = 0x69, F1 = 0x70, F24 = 0x87, Enter = 0x0D, Tab = 0x09, Back = 0x08;

    /// <summary>The keys that are only modifiers, which are still being pressed while they alone are down.</summary>
    private static readonly int[] ModifierKeys = [0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];

    /// <summary>
    /// <paramref name="text"/> read as a hotkey: modifiers by any name the core
    /// reads, in any case and order, then Space, a letter, a digit or F1 to F20.
    /// Null for text the core would never write as a hotkey.
    /// </summary>
    public static HotKeyKeys? Parse(string text)
    {
        var parts = text.Split('+').Select(part => part.Trim()).ToArray();
        if (parts.Length == 0 || parts[^1].Length == 0)
        {
            return null;
        }
        var modifiers = ModNoRepeat;
        foreach (var part in parts[..^1])
        {
            var flag = part.ToLowerInvariant() switch
            {
                "ctrl" or "control" => ModControl,
                "alt" or "option" or "opt" => ModAlt,
                "shift" => ModShift,
                "win" or "windows" or "super" or "cmd" or "command" or "meta" => ModWin,
                _ => 0u,
            };
            if (flag == 0)
            {
                return null;
            }
            modifiers |= flag;
        }
        var key = parts[^1].ToUpperInvariant();
        uint? virtualKey = key switch
        {
            "SPACE" => Space,
            [var only] when char.IsAsciiLetterUpper(only) || char.IsAsciiDigit(only) => only,
            ['F', .. var number] when int.TryParse(number, out var n) && n is >= 1 and <= 20 => (uint)(F1 + n - 1),
            _ => null,
        };
        return virtualKey is uint vk ? new HotKeyKeys(modifiers, vk) : null;
    }

    /// <summary>
    /// The keys pressed while a hotkey is recorded, written as Windows writes
    /// them, the Windows key first ("Win+Alt+Space"), for the core to take or
    /// refuse with its reason; null while only modifiers are down. A key a hotkey
    /// cannot use is still named ("Alt+Enter", "Ctrl+Key186"), so the core says why.
    /// </summary>
    public static string? FromPress(int virtualKey, Shell.Modifiers held)
    {
        if (ModifierKeys.Contains(virtualKey))
        {
            return null;
        }
        var key = virtualKey switch
        {
            Space => "Space",
            >= LetterA and <= LetterZ or >= Digit0 and <= Digit9 => ((char)virtualKey).ToString(),
            >= NumPad0 and <= NumPad9 => ((char)(Digit0 + virtualKey - NumPad0)).ToString(),
            >= F1 and <= F24 => $"F{virtualKey - F1 + 1}",
            Enter => "Enter",
            Tab => "Tab",
            Escape => "Esc",
            Back => "Backspace",
            _ => $"Key{virtualKey}",
        };
        var parts = new List<string>();
        if (held.HasFlag(Shell.Modifiers.Windows))
        {
            parts.Add("Win");
        }
        if (held.HasFlag(Shell.Modifiers.Control))
        {
            parts.Add("Ctrl");
        }
        if (held.HasFlag(Shell.Modifiers.Alt))
        {
            parts.Add("Alt");
        }
        if (held.HasFlag(Shell.Modifiers.Shift))
        {
            parts.Add("Shift");
        }
        parts.Add(key);
        return string.Join("+", parts);
    }

    /// <summary>Whether <paramref name="first"/> and <paramref name="second"/> press the same keys, however each is written ("Win+Alt+Space", "Alt+Super+Space").</summary>
    public static bool Same(string first, string second) =>
        Parse(first) is HotKeyKeys one && Parse(second) is HotKeyKeys other ? one == other : first == second;

    /// <summary>Whether the key stops recording a hotkey: Esc with no modifier, as on the Mac.</summary>
    public static bool Cancels(int virtualKey, Shell.Modifiers held) => virtualKey == Escape && held == Shell.Modifiers.None;
}

/// <summary>
/// The keys first-run setup offers (ADR 0008): Alt+Space, the shortcut people
/// expect from a launcher; when another app holds it, the first free of
/// Win+Alt+Space, then Alt+Shift+Space. Ctrl+Space is never offered: it switches
/// the input method for Chinese and other input languages.
/// </summary>
public static class HotKeyChoice
{
    /// <summary>The keys offered, in the order they are tried.</summary>
    public static readonly string[] Offered = ["Alt+Space", "Win+Alt+Space", "Alt+Shift+Space"];

    /// <summary>The first of <see cref="Offered"/>, other than the <paramref name="taken"/> keys, that <paramref name="isFree"/> says no other app holds; null when none is free.</summary>
    public static string? FirstFreeInstead(string taken, Func<string, bool> isFree) =>
        Offered.Where(keys => !HotKeyKeys.Same(keys, taken)).FirstOrDefault(isFree);

    /// <summary>What Settings says of <paramref name="keys"/> that type <paramref name="typed"/> until they are a hotkey, as Ctrl+Alt+Q types "@" on a German keyboard.</summary>
    public static string TypesMessage(string keys, string typed) =>
        $"{keys} types {typed switch { " " => "a space", "\u00A0" => "a non-breaking space", _ => typed }} on this keyboard. As a hotkey, it stops typing that in every app.";

    /// <summary>What setup says when another app holds <paramref name="keys"/>; for Alt+Space, the apps that usually do.</summary>
    public static string TakenMessage(string keys) =>
        HotKeyKeys.Same(keys, HotKeyStatus.DefaultKeys)
            ? $"{keys} is used by another app, often Copilot or PowerToys Run."
            : $"{keys} is used by another app.";
}
