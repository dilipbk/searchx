namespace Ferrolight.Shell;

/// <summary>One key pressed (<see cref="Up"/> false) or let go, by its virtual-key code.</summary>
public readonly record struct KeyStroke(ushort VirtualKey, bool Up);

/// <summary>The keys sent to the app that was in front to paste an entry put on the clipboard, as the Mac sends Command-V.</summary>
public static class PasteKeys
{
    private const ushort Control = 0x11;
    private const ushort Alt = 0x12;
    private const ushort V = 0x56;
    /// <summary>A virtual-key code Windows assigns to nothing.</summary>
    private const ushort Unassigned = 0xE8;

    /// <summary>
    /// Ctrl+V, pressed and let go. With Alt still held from Alt+Enter, Alt is let
    /// go first, or the app would get Ctrl+Alt+V, which is Paste Special in
    /// Office; and an unassigned key is pressed before, so letting go of Alt
    /// alone does not open the app's menu bar.
    /// </summary>
    public static IReadOnlyList<KeyStroke> Strokes(bool altHeld)
    {
        List<KeyStroke> strokes = [];
        if (altHeld)
        {
            strokes.AddRange([new(Unassigned, false), new(Unassigned, true), new(Alt, true)]);
        }
        strokes.AddRange([new(Control, false), new(V, false), new(V, true), new(Control, true)]);
        return strokes;
    }
}

/// <summary>
/// Whether Windows lets Ferrolight type into an app: it drops keys sent to a
/// window of a higher integrity level than the sender's, as an app run as
/// administrator is, without saying so, so this is asked before pasting.
/// </summary>
public static class Integrity
{
    /// <summary>
    /// Whether an app at <paramref name="ownLevel"/> may type into one at
    /// <paramref name="targetLevel"/> (mandatory integrity levels, such as
    /// 0x2000 for medium and 0x3000 for high). A level that could not be read
    /// (null) is taken to be above: reading it is refused for most apps run as
    /// administrator.
    /// </summary>
    public static bool CanTypeInto(uint ownLevel, uint? targetLevel) => targetLevel is uint level && level <= ownLevel;
}

/// <summary>The name a clipboard entry's app is listed by.</summary>
public static class SourceAppName
{
    /// <summary>
    /// The name of the app whose program is at <paramref name="path"/>: as the app
    /// list names it, when it is <paramref name="listed"/> there; otherwise its
    /// program's <paramref name="description"/>; otherwise its file name.
    /// </summary>
    public static string For(string path, string? listed, string? description) =>
        !string.IsNullOrWhiteSpace(listed) ? listed
        : !string.IsNullOrWhiteSpace(description) ? description.Trim()
        : Path.GetFileNameWithoutExtension(path.Replace('\\', '/'));
}
