using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Pasting into the app that was in front: the keys sent, whether Windows lets
/// Ferrolight type into that app at all, and the name an entry's app is listed by.
/// </summary>
public sealed class PastingTests
{
    private const ushort Control = 0x11, LeftShift = 0xA0, LeftAlt = 0xA4, RightAlt = 0xA5, LeftWindows = 0x5B, V = 0x56, Unassigned = 0xE8;

    [Fact]
    public void Ctrl_V_is_pressed_and_released()
    {
        Assert.Equal(
            [new KeyStroke(Control, false), new KeyStroke(V, false), new KeyStroke(V, true), new KeyStroke(Control, true)],
            PasteKeys.Strokes([]));
    }

    [Fact]
    public void Alt_still_held_from_Alt_Enter_is_let_go_first_without_opening_a_menu()
    {
        // Ctrl+Alt+V would be Paste Special; a key between Alt's press and release keeps its menu bar shut.
        var strokes = PasteKeys.Strokes(PasteKeys.Held(key => key == LeftAlt));

        Assert.Equal(
            [new KeyStroke(Unassigned, false), new KeyStroke(Unassigned, true), new KeyStroke(LeftAlt, true),
             new KeyStroke(Control, false), new KeyStroke(V, false), new KeyStroke(V, true), new KeyStroke(Control, true)],
            strokes);
    }

    [Fact]
    public void The_modifiers_of_a_hotkey_still_held_are_let_go_first_so_the_app_gets_Ctrl_V_alone()
    {
        ushort[] held = [Control, LeftShift, RightAlt, LeftWindows];

        var strokes = PasteKeys.Strokes(PasteKeys.Held(key => held.Contains((ushort)key)));

        // As the app has the keys at the moment V goes down.
        var down = held.ToHashSet();
        foreach (var stroke in strokes.TakeWhile(stroke => stroke.VirtualKey != V))
        {
            _ = stroke.Up ? down.Remove(stroke.VirtualKey) : down.Add(stroke.VirtualKey);
        }
        Assert.Equal([Control], down);
        // Alt or the Windows key let go alone would open a menu or Start.
        Assert.Equal(new KeyStroke(Unassigned, false), strokes[0]);
    }

    [Theory]
    [InlineData(0x2000u, 0x2000u, true)] // Both medium.
    [InlineData(0x3000u, 0x2000u, true)] // Ferrolight run as administrator, the app not.
    [InlineData(0x2000u, 0x3000u, false)] // The app run as administrator.
    [InlineData(0x2000u, 0x4000u, false)] // A system process.
    public void Windows_lets_an_app_type_only_into_apps_at_its_level_or_below(uint own, uint target, bool canType)
    {
        Assert.Equal(canType, Integrity.CanTypeInto(own, target));
    }

    [Fact]
    public void An_app_whose_level_cannot_be_read_is_taken_to_be_above()
    {
        Assert.False(Integrity.CanTypeInto(0x2000, null));
    }

    [Fact]
    public void An_entrys_app_is_named_as_the_app_list_names_it()
    {
        Assert.Equal("Notepad", SourceAppName.For(@"C:\Windows\notepad.exe", listed: "Notepad", description: "Notepad.exe"));
    }

    [Fact]
    public void An_app_not_in_the_list_is_named_by_its_description_or_else_its_file_name()
    {
        Assert.Equal("Windows Explorer", SourceAppName.For(@"C:\Windows\explorer.exe", listed: null, description: "Windows Explorer"));
        Assert.Equal("tool", SourceAppName.For(@"D:\bin\tool.exe", listed: null, description: " "));
        Assert.Equal("", SourceAppName.For("", listed: null, description: null));
    }
}
