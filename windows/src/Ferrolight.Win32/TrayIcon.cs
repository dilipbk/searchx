using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Gdi;
using Windows.Win32.UI.Accessibility;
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
    /// <summary>"Download exchange rates": turn the daily download of exchange rates off, or on.</summary>
    DownloadExchangeRates,
    /// <summary>Forget every calculation kept.</summary>
    ClearCalculationHistory,
    /// <summary>"Pause query history": stop keeping the Queries something is chosen for, which come back as Suggestions, or keep them again.</summary>
    PauseQueryHistory,
    /// <summary>Forget every past Query, so none comes back as a Suggestion.</summary>
    ClearQueryHistory,
    /// <summary>Forget what Ferrolight learned, once the person confirms it.</summary>
    ForgetLearned,
    Quit,
    /// <summary>Show the panel narrowed to the clipboard history.</summary>
    ShowClipboardHistory,
    /// <summary>"Keep clipboard history": start keeping what is copied, or stop, keeping what is kept.</summary>
    KeepClipboardHistory,
    /// <summary>"Pause clipboard history": stop recording copies for now, or record them again.</summary>
    PauseClipboardHistory,
    KeepClipboardFor1Day,
    KeepClipboardFor7Days,
    KeepClipboardFor30Days,
    KeepClipboardFor90Days,
    /// <summary>Delete every clipboard entry that is not pinned.</summary>
    ClearClipboardHistory,
    /// <summary>Open the settings window.</summary>
    Settings,
    /// <summary>Show first-run setup again, where it was left; offered only while it is due.</summary>
    ContinueSetup,
    /// <summary>Ask GitHub, once, whether a newer version has been released (ADR 0006).</summary>
    CheckForUpdates,
}

/// <summary>
/// How the clipboard history stands as the menu opens: whether the person keeps
/// one (<paramref name="On"/>), whether recording is paused, how many days
/// entries are kept, and, when it is kept but could not be opened, why.
/// </summary>
public sealed record ClipboardMenuState(bool On, bool Paused, uint KeepDays, string? Problem)
{
    /// <summary>Whether it is open, so it can be paused and cleared.</summary>
    public bool IsOpen => On && Problem is null;
}

/// <summary>How things stand as the menu opens, which its lines say.</summary>
/// <param name="HotKeyLine">Whether the hotkey works.</param>
/// <param name="IndexLine">
/// How far the file index has got: read as the menu opens, then every
/// <see cref="TrayIcon.IndexLineEvery"/> ms while it stays open, and never while
/// it is closed.
/// </param>
/// <param name="DownloadExchangeRates">Whether the daily download of exchange rates is on, ticking "Download exchange rates".</param>
/// <param name="QueryHistoryPaused">Whether keeping the Query History is paused, ticking "Pause query history".</param>
/// <param name="Clipboard">How the clipboard history stands.</param>
/// <param name="SetupDue">Whether first-run setup is still to be finished, offering "Continue setup…".</param>
/// <param name="ClipboardHotKeyLine">Whether the clipboard history's hotkey works; null while there is none.</param>
/// <param name="WindowsHotKeyLine">Whether the open windows' hotkey works; null while there is none.</param>
public sealed record TrayMenuState(string HotKeyLine, Func<string> IndexLine, bool DownloadExchangeRates, bool QueryHistoryPaused, ClipboardMenuState Clipboard, bool SetupDue = false, string? ClipboardHotKeyLine = null, string? WindowsHotKeyLine = null);

/// <summary>
/// One line of the menu: a <see cref="Choice"/>, a submenu of
/// <see cref="Children"/>, a greyed line saying how something stands, or a
/// separator. The underlined letter of a choice, after its <c>&amp;</c>, chooses
/// it from the keyboard. A choice that cannot be made now is greyed
/// (<see cref="Enabled"/> false).
/// </summary>
public sealed record TrayMenuItem(
    string Text, TrayChoice Choice = TrayChoice.None, bool Ticked = false, bool IsIndexLine = false, bool Enabled = true,
    IReadOnlyList<TrayMenuItem>? Submenu = null)
{
    /// <summary>The line between groups of entries.</summary>
    public static TrayMenuItem Separator { get; } = new("");

    /// <summary>The lines of the submenu it opens; empty for any other line.</summary>
    public IReadOnlyList<TrayMenuItem> Children => Submenu ?? [];

    public bool IsSeparator => Text.Length == 0 && Choice == TrayChoice.None;

    /// <summary>Whether it says how something stands, greyed, and chooses nothing.</summary>
    public bool IsStatus => !IsSeparator && Choice == TrayChoice.None && Children.Count == 0;
}

/// <summary>
/// Ferrolight's icon in the notification area, the only place it shows itself
/// while the panel is hidden: no taskbar button and no Alt+Tab entry. Its menu
/// says whether the hotkey works and how far the file index has got, shows and
/// clears the Calculation History, turns the exchange-rate download off and on,
/// pauses and clears the Query History, keeps, shows, pauses and clears the
/// clipboard history, forgets what was learned, and quits. It also tells of
/// what happened out of sight, as a notification.
/// </summary>
public sealed unsafe class TrayIcon(nint hwnd) : IDisposable
{
    private const uint IconId = 1;
    // A choice's command is its TrayChoice; a line saying how something stands has one from here on, by its position.
    private const uint StatusCommands = 100;
    private const nuint IndexTimer = 1;

    /// <summary>How often the file index's line is read again while the menu is open.</summary>
    public const uint IndexLineEvery = 1000;

    // The open menu's file index line, kept current by a timer while it is open.
    // One menu is open at a time, on the interface's thread.
    private static HMENU s_openMenu;
    private static uint s_indexCommand;
    private static Func<string>? s_indexLine;
    private static string? s_shownIndexLine;
    // NIN_KEYSELECT: NIN_SELECT with NINF_KEY.
    private const uint KeySelect = PInvoke.NIN_SELECT | 0x1;

    private HICON _icon;

    /// <summary>Whether the icon is in the notification area.</summary>
    public bool IsAdded { get; private set; }

    /// <summary>The taskbar's theme when the glyph shown was chosen: the dark glyph on a light taskbar, the white one on a dark one.</summary>
    public TaskbarTheme Theme { get; private set; }

    /// <summary>Adds the icon, or adds it again after Explorer restarted. Returns whether Windows took it.</summary>
    public bool Add()
    {
        if (_icon.IsNull)
        {
            Theme = TaskbarNow();
            _icon = Glyph(Theme, GlyphSize());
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

    /// <summary>
    /// Shows the glyph for the taskbar's theme now, if that changed since it was
    /// chosen: called whenever Windows says a setting changed, as it does when
    /// its mode or contrast theme changes. Returns whether the glyph changed.
    /// </summary>
    public bool FollowTaskbar()
    {
        var theme = TaskbarNow();
        if (theme == Theme && !_icon.IsNull)
        {
            return false;
        }
        var icon = Glyph(theme, GlyphSize());
        if (icon.IsNull)
        {
            return false;
        }
        var old = _icon;
        (_icon, Theme) = (icon, theme);
        if (IsAdded)
        {
            var data = IconIdentity();
            data.uFlags = NOTIFY_ICON_DATA_FLAGS.NIF_ICON;
            data.hIcon = icon;
            PInvoke.Shell_NotifyIcon(NOTIFY_ICON_MESSAGE.NIM_MODIFY, in data);
        }
        if (!old.IsNull)
        {
            PInvoke.DestroyIcon(old);
        }
        return true;
    }

    /// <summary>The taskbar's theme as Windows is set now: its own mode, or a contrast theme's background (<see cref="TrayGlyph.For"/>).</summary>
    public static TaskbarTheme TaskbarNow() =>
        TrayGlyph.For(CommandRunner.SystemUsesLightTheme(), ContrastThemeOn(), ContrastBackground());

    /// <summary>A contrast theme's background, which colours the taskbar while it is on, as GetSysColor gives it (0x00BBGGRR).</summary>
    public static uint ContrastBackground() => PInvoke.GetSysColor(SYS_COLOR_INDEX.COLOR_WINDOW);

    /// <summary>Whether Windows is in a contrast theme.</summary>
    public static bool ContrastThemeOn()
    {
        var contrast = new HIGHCONTRASTW { cbSize = (uint)sizeof(HIGHCONTRASTW) };
        return PInvoke.SystemParametersInfo(SYSTEM_PARAMETERS_INFO_ACTION.SPI_GETHIGHCONTRAST, contrast.cbSize, &contrast, 0)
            && contrast.dwFlags.HasFlag(HIGHCONTRASTW_FLAGS.HCF_HIGHCONTRASTON);
    }

    /// <summary>The glyph for <paramref name="theme"/> as Windows draws it at <paramref name="size"/> pixels, for the tests and pictures.</summary>
    public static IconImage? GlyphPicture(TaskbarTheme theme, int size)
    {
        var icon = Glyph(theme, size);
        if (icon.IsNull)
        {
            return null;
        }
        try
        {
            return Icons.Drawn(icon, size);
        }
        finally
        {
            PInvoke.DestroyIcon(icon);
        }
    }

    private static HICON Glyph(TaskbarTheme theme, int size) => AppIcon.FromIco(AppIcon.Carried(TrayGlyph.ResourceName(theme)), size);

    /// <summary>The notification area's icon size: a small icon, at the scale of the main monitor.</summary>
    private static int GlyphSize() => PInvoke.GetSystemMetricsForDpi(SYSTEM_METRICS_INDEX.SM_CXSMICON, PInvoke.GetDpiForSystem());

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

    /// <summary>The days clipboard entries can be kept for from the menu, as on the Mac, with the choice of each.</summary>
    private static readonly (uint Days, TrayChoice Choice, string Text)[] KeepForChoices =
    [
        (1, TrayChoice.KeepClipboardFor1Day, "&1 day"),
        (7, TrayChoice.KeepClipboardFor7Days, "&7 days"),
        (30, TrayChoice.KeepClipboardFor30Days, "&30 days"),
        (90, TrayChoice.KeepClipboardFor90Days, "&90 days"),
    ];

    /// <summary>How many days <paramref name="choice"/> keeps clipboard entries for; null for any other choice.</summary>
    public static uint? KeepDays(TrayChoice choice) =>
        KeepForChoices.FirstOrDefault(keep => keep.Choice == choice) is { Days: > 0 } keep ? keep.Days : null;

    /// <summary>
    /// The menu's lines as things stand in <paramref name="state"/>, in the Mac's
    /// order: showing the Calculation History and the clipboard history first,
    /// then whether the hotkeys work, how far the file index has got and why the
    /// clipboard history could not be opened, if it could not, then the settings
    /// and what forgets, and quitting last. Reads the file index's line once.
    /// </summary>
    public static IReadOnlyList<TrayMenuItem> MenuItems(TrayMenuState state)
    {
        var clipboard = state.Clipboard;
        List<TrayMenuItem> items =
        [
            new("Show &calculation history", TrayChoice.ShowCalculationHistory),
            new("&Show clipboard history", TrayChoice.ShowClipboardHistory),
            TrayMenuItem.Separator,
            new(state.HotKeyLine),
        ];
        if (state.ClipboardHotKeyLine is string clipboardHotKey)
        {
            items.Add(new(clipboardHotKey));
        }
        if (state.WindowsHotKeyLine is string windowsHotKey)
        {
            items.Add(new(windowsHotKey));
        }
        items.Add(new(state.IndexLine(), IsIndexLine: true));
        if (clipboard.On && clipboard.Problem is string problem)
        {
            items.Add(new(ClipboardHistoryOpener.UnavailableLine(problem)));
        }
        items.AddRange(
        [
            TrayMenuItem.Separator,
            new("&Download exchange rates", TrayChoice.DownloadExchangeRates, Ticked: state.DownloadExchangeRates),
            new("C&lear calculation history", TrayChoice.ClearCalculationHistory),
            new("&Pause query history", TrayChoice.PauseQueryHistory, Ticked: state.QueryHistoryPaused),
            new("Clear query &history", TrayChoice.ClearQueryHistory),
            TrayMenuItem.Separator,
            new("&Keep clipboard history", TrayChoice.KeepClipboardHistory, Ticked: clipboard.On),
            new("Pa&use clipboard history", TrayChoice.PauseClipboardHistory, Ticked: clipboard.Paused, Enabled: clipboard.IsOpen),
            new("Keep e&ntries for", Submenu: [.. KeepForChoices.Select(keep => new TrayMenuItem(keep.Text, keep.Choice, Ticked: keep.Days == clipboard.KeepDays))]),
            new("Clear clip&board history", TrayChoice.ClearClipboardHistory, Enabled: clipboard.IsOpen),
            TrayMenuItem.Separator,
            // The dots say it asks first.
            new("&Forget what Ferrolight learned…", TrayChoice.ForgetLearned),
            TrayMenuItem.Separator,
            new("Se&ttings…", TrayChoice.Settings),
        ]);
        if (state.SetupDue)
        {
            items.Add(new("Continue s&etup…", TrayChoice.ContinueSetup));
        }
        items.AddRange(
        [
            // Asks GitHub only when chosen, and sends nothing about the person (ADR 0006).
            new("Check for upd&ates…", TrayChoice.CheckForUpdates),
            TrayMenuItem.Separator,
            new("&Quit Ferrolight", TrayChoice.Quit),
        ]);
        return items;
    }

    /// <summary>
    /// Shows the menu at (<paramref name="x"/>, <paramref name="y"/>), its lines as
    /// <see cref="MenuItems"/> gives them for <paramref name="state"/>, and returns
    /// what was chosen. The file index's line is kept current while it stays open.
    /// </summary>
    public TrayChoice ShowMenu(int x, int y, TrayMenuState state)
    {
        // A submenu is destroyed with the menu it is in.
        var menu = Menu(MenuItems(state));
        try
        {
            // The menu closes when clicked away only if its window is in front.
            PInvoke.SetForegroundWindow((HWND)hwnd);
            const TRACK_POPUP_MENU_FLAGS flags = TRACK_POPUP_MENU_FLAGS.TPM_RETURNCMD | TRACK_POPUP_MENU_FLAGS.TPM_RIGHTBUTTON | TRACK_POPUP_MENU_FLAGS.TPM_NONOTIFY;
            // The menu runs its own message loop until it closes, which still
            // calls a timer's function: so the line is kept current while it is open.
            s_openMenu = menu;
            s_indexLine = state.IndexLine;
            PInvoke.SetTimer((HWND)hwnd, IndexTimer, IndexLineEvery, &OnIndexTimer);
            BOOL chosen;
            try
            {
                chosen = PInvoke.TrackPopupMenuEx(menu, (uint)flags, x, y, (HWND)hwnd, null);
            }
            finally
            {
                // However the menu ends, its timer ends with it (#97).
                PInvoke.KillTimer((HWND)hwnd, IndexTimer);
                s_openMenu = HMENU.Null;
                s_indexLine = null;
            }
            PInvoke.PostMessage((HWND)hwnd, PInvoke.WM_NULL, default, default);
            // Nothing chosen is 0; a line saying how something stands cannot be chosen.
            return chosen.Value is > 0 and < (int)StatusCommands ? (TrayChoice)chosen.Value : TrayChoice.None;
        }
        finally
        {
            PInvoke.DestroyMenu(menu);
        }
    }

    /// <summary>A menu of <paramref name="items"/>, its submenus made with it.</summary>
    private static HMENU Menu(IReadOnlyList<TrayMenuItem> items)
    {
        var menu = PInvoke.CreatePopupMenu();
        for (var position = 0; position < items.Count; position++)
        {
            var item = items[position];
            if (item.IsSeparator)
            {
                PInvoke.AppendMenu(menu, MENU_ITEM_FLAGS.MF_SEPARATOR, 0, (PCWSTR)null);
                continue;
            }
            var itemFlags = MENU_ITEM_FLAGS.MF_STRING;
            nuint command;
            if (item.Children.Count > 0)
            {
                itemFlags |= MENU_ITEM_FLAGS.MF_POPUP;
                command = (nuint)Menu(item.Children).Value;
            }
            else
            {
                command = item.IsStatus ? StatusCommands + (uint)position : (uint)item.Choice;
            }
            if (item.IsStatus || !item.Enabled)
            {
                itemFlags |= MENU_ITEM_FLAGS.MF_GRAYED;
            }
            if (item.Ticked)
            {
                itemFlags |= MENU_ITEM_FLAGS.MF_CHECKED;
            }
            fixed (char* text = item.Text)
            {
                PInvoke.AppendMenu(menu, itemFlags, command, text);
            }
            if (item.IsIndexLine)
            {
                s_indexCommand = (uint)command;
                s_shownIndexLine = item.Text;
            }
        }
        return menu;
    }

    /// <summary>
    /// Tells the person something that happened out of sight, as a notification
    /// from the icon: <paramref name="title"/> in bold, then <paramref name="text"/>.
    /// Windows keeps it quiet while the person does not want to be disturbed.
    /// False if Windows did not take it.
    /// </summary>
    public bool Notify(string title, string text)
    {
        if (!IsAdded)
        {
            return false;
        }
        var data = IconIdentity();
        data.uFlags = NOTIFY_ICON_DATA_FLAGS.NIF_INFO;
        data.szInfoTitle = title;
        data.szInfo = text;
        data.dwInfoFlags = NOTIFY_ICON_INFOTIP_FLAGS.NIIF_INFO | NOTIFY_ICON_INFOTIP_FLAGS.NIIF_RESPECT_QUIET_TIME;
        return PInvoke.Shell_NotifyIcon(NOTIFY_ICON_MESSAGE.NIM_MODIFY, in data);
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
                PInvoke.ModifyMenu(s_openMenu, s_indexCommand, MENU_ITEM_FLAGS.MF_BYCOMMAND | MENU_ITEM_FLAGS.MF_STRING | MENU_ITEM_FLAGS.MF_GRAYED, s_indexCommand, text);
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
