namespace Ferrolight.Shell;

/// <summary>The modifier keys held with another key.</summary>
[Flags]
public enum Modifiers
{
    None = 0,
    Control = 1,
    Shift = 2,
    Alt = 4,
    Windows = 8,
}

/// <summary>What a press of Delete in the panel is.</summary>
public enum ForgetPress
{
    /// <summary>Not the forget key: the search field has it, as any text box would.</summary>
    NotForget,

    /// <summary>The forget key, pressed: forgets what learning did for the selected Result.</summary>
    Forget,

    /// <summary>The forget key, still held down and repeating: it does nothing more.</summary>
    Repeat,
}

/// <summary>
/// Ctrl+Shift+Delete, with no other modifier, forgets what was learned for the
/// selected Result, as Shift-Command-Delete with no other does on the Mac. Held
/// down, it forgets once: with nothing typed, each press selects the next Item
/// listed, which a repeat would forget too.
/// </summary>
public static class ForgetKey
{
    /// <summary>What Delete with <paramref name="held"/> is; <paramref name="repeated"/> when the key was already down.</summary>
    public static ForgetPress Read(Modifiers held, bool repeated) =>
        held != (Modifiers.Control | Modifiers.Shift) ? ForgetPress.NotForget
        : repeated ? ForgetPress.Repeat
        : ForgetPress.Forget;
}
