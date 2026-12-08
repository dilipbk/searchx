using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Shell;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>What happened to the notification-area icon.</summary>
public enum TrayEvent
{
    None,
    /// <summary>Clicked, or chosen with the keyboard: show or hide the panel.</summary>
    Activate,
    /// <summary>Right-clicked, or its menu asked for with the keyboard: show the menu at the given point.</summary>
    Menu,
}

/// <summary>The menu entry chosen.</summary>
public enum TrayChoice
{
    None,
    /// <summary>Show the panel with <c>=</c> typed, listing the Calculation History.</summary>
    ShowCalculationHistory,
    /// <summary>Turn the daily download of exchange rates off, or on.</summary>
    ToggleExchangeRates,
    /// <summary>Forget every calculation kept.</summary>
    ClearCalculationHistory,
    /// <summary>Forget what Ferrolight learned, once the person confirms it.</summary>
    ForgetLearned,
    Quit,
}

/// <summary>
/// Ferrolight's icon in the notification area, the only place it shows itself
/// while the panel is hidden: no taskbar button and no Alt+Tab entry. Its menu
/// says whether the hotkey works and how far the file index has got, shows and
/// clears the Calculation History, turns the exchange-rate download off and on,
/// forgets what was learned, and quits.
/// </summary>
public sealed unsafe class TrayIcon(nint hwnd) : IDisposable
{
    private const uint IconId = 1;
    private const uint QuitCommand = 2;
    private const uint HotKeyCommand = 1;
    private const uint IndexCommand = 3;
    private const uint ForgetLearnedCommand = 4;
    private const uint CalculationHistoryCommand = 5;
    private const uint ExchangeRatesCommand = 6;
    private const uint ClearCalculationsCommand = 7;
    private const nuint IndexTimer = 1;

    /// <summary>How often the file index's line is read again while the menu is open.</summary>
    public const uint IndexLineEvery = 1000;

    // The open menu's file index line, kept current by a timer while it is open.
    // One menu is open at a time, on the interface's thread.
    private static HMENU s_openMenu;
    private static Func<string>? s_indexLine;
    private static string? s_shownIndexLine;
    // NIN_KEYSELECT: NIN_SELECT with NINF_KEY.
    private const uint KeySelect = PInvoke.NIN_SELECT | 0x1;

    private HICON _icon;

    /// <summary>Whether the icon is in the notification area.</summary>
    public bool IsAdded { get; private set; }

    /// <summary>Adds the icon, or adds it again after Explorer restarted. Returns whether Windows took it.</summary>
    public bool Add()
    {
        if (_icon.IsNull)
        {
            // Windows' own search icon until Ferrolight has artwork of its own.
            var stock = new SHSTOCKICONINFO { cbSize = (uint)sizeof(SHSTOCKICONINFO) };
            if (PInvoke.SHGetStockIconInfo(SHSTOCKICONID.SIID_FIND, SHGSI_FLAGS.SHGSI_ICON | SHGSI_FLAGS.SHGSI_SMALLICON, ref stock).Succeeded)
            {
                _icon = stock.hIcon;
            }
        }
        var data = IconIdentity();
        data.uFlags = NOTIFY_ICON_DATA_FLAGS.NIF_MESSAGE | NOTIFY_ICON_DATA_FLAGS.NIF_ICON | NOTIFY_ICON_DATA_FLAGS.NIF_TIP | NOTIFY_ICON_DATA_FLAGS.NIF_SHOWTIP;
        data.uCallbackMessage = Messages.TrayIcon;
        data.hIcon = _icon;
        data.szTip = "Ferrolight";
        IsAdded = PInvoke.Shell_NotifyIcon(NOTIFY_ICON_MESSAGE.NIM_ADD, in data);
        if (IsAdded)
        {
            data.uVersion = PInvoke.NOTIFYICON_VERSION_4;
            PInvoke.Shell_NotifyIcon(NOTIFY_ICON_MESSAGE.NIM_SETVERSION, in data);
        }
        return IsAdded;
    }

    /// <summary>Reads the icon's callback message: what happened, and where (for the menu), in screen pixels.</summary>
    public static TrayEvent Read(nuint wParam, nint lParam, out int x, out int y)
    {
        // With NOTIFYICON_VERSION_4 the event is in lParam's low word and the point in wParam.
        x = (short)(wParam & 0xFFFF);
        y = (short)((wParam >> 16) & 0xFFFF);
        return (uint)(lParam & 0xFFFF) switch
        {
            PInvoke.NIN_SELECT or KeySelect => TrayEvent.Activate,
            PInvoke.WM_CONTEXTMENU => TrayEvent.Menu,
            _ => TrayEvent.None,
        };
    }

    /// <summary>
    /// Shows the menu at (<paramref name="x"/>, <paramref name="y"/>) and returns what
    /// was chosen. <paramref name="indexLine"/> says how far the file index has got:
    /// it is read as the menu opens, then every <see cref="IndexLineEvery"/> ms while
    /// it stays open, and never while it is closed. "Download exchange rates" is
    /// ticked when <paramref name="downloadsExchangeRates"/>.
    /// </summary>
    public TrayChoice ShowMenu(int x, int y, string hotKeyLine, Func<string> indexLine, bool downloadsExchangeRates)
    {
        var menu = PInvoke.CreatePopupMenu();
        try
        {
            s_shownIndexLine = indexLine();
            fixed (char* hotKeyText = hotKeyLine)
            fixed (char* indexText = s_shownIndexLine)
            // The underlined letters choose them from the keyboard; the dots say it asks first.
            fixed (char* historyText = "Show &calculation history")
            fixed (char* ratesText = "&Download exchange rates")
            fixed (char* clearText = "C&lear calculation history")
            fixed (char* forgetText = "&Forget what Ferrolight learned…")
            fixed (char* quitText = "&Quit Ferrolight")
            {
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING | MENU_ITEM_FLAGS.MF_GRAYED, HotKeyCommand, hotKeyText);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING | MENU_ITEM_FLAGS.MF_GRAYED, IndexCommand, indexText);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_SEPARATOR, 0, (PCWSTR)null);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING, CalculationHistoryCommand, historyText);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_SEPARATOR, 0, (PCWSTR)null);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING | (downloadsExchangeRates ? MENU_ITEM_FLAGS.MF_CHECKED : MENU_ITEM_FLAGS.MF_UNCHECKED), ExchangeRatesCommand, ratesText);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING, ClearCalculationsCommand, clearText);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING, ForgetLearnedCommand, forgetText);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_SEPARATOR, 0, (PCWSTR)null);
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_STRING, QuitCommand, quitText);
            }
            // The menu closes when clicked away only if its window is in front.
            PInvoke.SetForegroundWindow((HWND)hwnd);
            const TRACK_POPUP_MENU_FLAGS flags = TRACK_POPUP_MENU_FLAGS.TPM_RETURNCMD | TRACK_POPUP_MENU_FLAGS.TPM_RIGHTBUTTON | TRACK_POPUP_MENU_FLAGS.TPM_NONOTIFY;
            // The menu runs its own message loop until it closes, which still
            // calls a timer's function: so the line is kept current while it is open.
            s_openMenu = menu;
            s_indexLine = indexLine;
            PInvoke.SetTimer((HWND)hwnd, IndexTimer, IndexLineEvery, &OnIndexTimer);
            var chosen = PInvoke.TrackPopupMenuEx(menu, (uint)flags, x, y, (HWND)hwnd, null);
            PInvoke.KillTimer((HWND)hwnd, IndexTimer);
            s_openMenu = HMENU.Null;
            s_indexLine = null;
            PInvoke.PostMessage((HWND)hwnd, PInvoke.WM_NULL, default, default);
            return (uint)chosen.Value switch
            {
                QuitCommand => TrayChoice.Quit,
                ForgetLearnedCommand => TrayChoice.ForgetLearned,
                CalculationHistoryCommand => TrayChoice.ShowCalculationHistory,
                ExchangeRatesCommand => TrayChoice.ToggleExchangeRates,
                ClearCalculationsCommand => TrayChoice.ClearCalculationHistory,
                _ => TrayChoice.None,
            };
        }
        finally
        {
            PInvoke.DestroyMenu(menu);
        }
    }

    /// <summary>While the menu is open: reads the file index's line again and, if it changed, shows it.</summary>
    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
    private static void OnIndexTimer(HWND hwnd, uint message, nuint id, uint time)
    {
        try
        {
            if (s_openMenu.IsNull || s_indexLine is null || s_indexLine() is not string line || line == s_shownIndexLine)
            {
                return;
            }
            s_shownIndexLine = line;
            fixed (char* text = line)
            {
                PInvoke.ModifyMenu(s_openMenu, IndexCommand, MENU_ITEM_FLAGS.MF_BYCOMMAND | MENU_ITEM_FLAGS.MF_STRING | MENU_ITEM_FLAGS.MF_GRAYED, IndexCommand, text);
            }
            // The menu's window draws the new text once told to.
            if (OpenMenus.Find() is OpenMenu open)
            {
                PInvoke.InvalidateRect((HWND)open.Handle, (RECT*)null, true);
            }
        }
        catch (Exception exception)
        {
            Log.Error($"the menu's file index line could not be updated: {exception.Message}");
        }
    }

    public void Dispose()
    {
        if (IsAdded)
        {
            var data = IconIdentity();
            PInvoke.Shell_NotifyIcon(NOTIFY_ICON_MESSAGE.NIM_DELETE, in data);
            IsAdded = false;
        }
        if (!_icon.IsNull)
        {
            PInvoke.DestroyIcon(_icon);
            _icon = HICON.Null;
        }
    }

    /// <summary>What names this icon to Windows, its window and id, which every change to it starts from.</summary>
    private NOTIFYICONDATAW IconIdentity() => new()
    {
        cbSize = (uint)sizeof(NOTIFYICONDATAW),
        hWnd = (HWND)hwnd,
        uID = IconId,
    };
}
