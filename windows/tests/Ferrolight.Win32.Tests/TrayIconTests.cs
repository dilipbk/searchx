using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// Reading the notification-area icon's callback message, as Windows sends it
/// with NOTIFYICON_VERSION_4: the event in lParam's low word, the icon's id in
/// its high word, and the point in wParam.
/// </summary>
public class TrayIconTests
{
    private const uint NinSelect = 0x400;
    private const uint NinKeySelect = 0x401;
    private const uint WmContextMenu = 0x7B;
    private const uint WmMouseMove = 0x200;
    private const uint IconId = 1;

    private static nint LParam(uint message) => (nint)((IconId << 16) | message);

    private static nuint WParam(int x, int y) => (nuint)(((uint)(ushort)(short)y << 16) | (ushort)(short)x);

    [Fact]
    public void A_click_on_the_icon_shows_or_hides_the_panel()
    {
        Assert.Equal(TrayEvent.Activate, TrayIcon.Read(WParam(1800, 1050), LParam(NinSelect), out _, out _));
    }

    [Fact]
    public void Choosing_the_icon_with_the_keyboard_does_the_same()
    {
        Assert.Equal(TrayEvent.Activate, TrayIcon.Read(WParam(1800, 1050), LParam(NinKeySelect), out _, out _));
    }

    [Fact]
    public void A_right_click_asks_for_the_menu_where_the_pointer_is()
    {
        Assert.Equal(TrayEvent.Menu, TrayIcon.Read(WParam(1800, 1050), LParam(WmContextMenu), out var x, out var y));
        Assert.Equal((1800, 1050), (x, y));
    }

    [Fact]
    public void A_point_on_a_monitor_left_of_or_above_the_main_one_stays_negative()
    {
        TrayIcon.Read(WParam(-1200, -40), LParam(WmContextMenu), out var x, out var y);
        Assert.Equal((-1200, -40), (x, y));
    }

    [Fact]
    public void Any_other_message_from_the_icon_is_ignored()
    {
        Assert.Equal(TrayEvent.None, TrayIcon.Read(WParam(10, 10), LParam(WmMouseMove), out _, out _));
    }
}
