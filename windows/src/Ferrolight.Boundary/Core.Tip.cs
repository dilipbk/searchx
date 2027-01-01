using Ferrolight.Boundary.Interop;

namespace Ferrolight.Boundary;

/// <summary>What Flick holds up for a Tip: a FERROLIGHT_TIP_SIGN_ code.</summary>
public enum TipSign : uint
{
    /// <summary>No sign: Flick sleeps.</summary>
    None = Native.FERROLIGHT_TIP_SIGN_NONE,
    Slash = Native.FERROLIGHT_TIP_SIGN_SLASH,
    EqualsSign = Native.FERROLIGHT_TIP_SIGN_EQUALS,
    Percent = Native.FERROLIGHT_TIP_SIGN_PERCENT,
    Coin = Native.FERROLIGHT_TIP_SIGN_COIN,
    Clock = Native.FERROLIGHT_TIP_SIGN_CLOCK,

    /// <summary>The initials "vsc".</summary>
    Initials = Native.FERROLIGHT_TIP_SIGN_INITIALS,
    Menu = Native.FERROLIGHT_TIP_SIGN_MENU,

    /// <summary>The number 1.</summary>
    Number = Native.FERROLIGHT_TIP_SIGN_NUMBER,
    Clipboard = Native.FERROLIGHT_TIP_SIGN_CLIPBOARD,

    /// <summary>A star, and Flick beams.</summary>
    Star = Native.FERROLIGHT_TIP_SIGN_STAR,

    /// <summary>A Tab key.</summary>
    Tab = Native.FERROLIGHT_TIP_SIGN_TAB,
    Eye = Native.FERROLIGHT_TIP_SIGN_EYE,

    /// <summary>The Keyword "g", and a space.</summary>
    Keyword = Native.FERROLIGHT_TIP_SIGN_KEYWORD,

    /// <summary>Two keys, one a "P".</summary>
    Hotkey = Native.FERROLIGHT_TIP_SIGN_HOTKEY,

    /// <summary>Lines of text, with a cursor after the last.</summary>
    Snippet = Native.FERROLIGHT_TIP_SIGN_SNIPPET,

    /// <summary>A window.</summary>
    Window = Native.FERROLIGHT_TIP_SIGN_WINDOW,
}

/// <summary>
/// One short line about something Ferrolight can do, shown in the Preview while
/// no Result is selected, with Flick holding up its sign (ADR 0013). The core
/// words it with Windows' keys.
/// </summary>
public sealed record Tip(string Title, string Text, TipSign Sign);

/// <summary>The Tips: which comes next.</summary>
public sealed unsafe partial class Core
{
    /// <summary>
    /// The Tip after the last one shown, in the core's fixed order, wrapping
    /// round and leaving out any about something switched off in Settings.
    /// Which was last lasts only until the core is disposed. Quick; reads no file.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    /// <exception cref="InvalidOperationException">The core gave no Tip.</exception>
    public Tip NextTip()
    {
        using var core = Hold();
        FerrolightTip read;
        if (!Native.ferrolight_core_next_tip(core.Pointer, &read))
        {
            throw new InvalidOperationException("The core gave no Tip.");
        }
        return new Tip(Utf8.Read(read.title, read.title_len), Utf8.Read(read.text, read.text_len), (TipSign)read.sign);
    }
}
