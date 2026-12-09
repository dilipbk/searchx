namespace Ferrolight.Win32.Tests;

/// <summary>
/// The tests that use the real clipboard, and the one message window a process
/// may have: run one at a time, never beside each other.
/// </summary>
internal static class ClipboardCollection
{
    public const string Name = "The clipboard";
}
