using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Dwm;
using Windows.Win32.System.Com;
using Windows.Win32.System.Com.StructuredStorage;
using Windows.Win32.System.Variant;
using Windows.Win32.UI.Shell;
using Windows.Win32.UI.Shell.PropertiesSystem;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// The windows of running apps, as the taskbar lists them: which app each is of,
/// bringing one to the front, minimising and closing it, for an app's hotkey (ADR 0020)
/// and for listing them (ADR 0022).
/// Call on a thread in a single-threaded apartment, as the interface's is.
/// </summary>
public static unsafe class AppWindows
{
    /// <summary>
    /// The windows a person can switch to, front to back, those minimised
    /// after the others and the last minimised last: visible, with no owner, not tool windows, nor the
    /// desktop itself, on any virtual desktop.
    /// </summary>
    public static IReadOnlyList<nint> All()
    {
        var found = new List<nint>();
        var handle = GCHandle.Alloc(found);
        try
        {
            PInvoke.EnumWindows(&Add, (LPARAM)GCHandle.ToIntPtr(handle));
        }
        finally
        {
            handle.Free();
        }
        return found.Where(IsOpen).ToArray();
    }

    /// <summary>
    /// The open windows of the other apps, the one used last first as far as Windows says, for
    /// the core to list (ADR 0022). <paramref name="appOf"/> gives the name of a window's app and where its
    /// icon is. Asks Windows alone, never the app, so one that hangs holds up nothing here.
    /// </summary>
    public static IReadOnlyList<OpenWindow> Listed(Func<WindowOwner, (string Name, string Locator)> appOf)
    {
        var windows = All().Where(window => !IsOwn(window)).ToLookup(IsMinimised);
        // The last minimised is the one used last of those, and the last of all.
        return windows[false].Concat(windows[true].Reverse()).Select(window =>
        {
            var (name, locator) = appOf(OwnerOf(window));
            return new OpenWindow((ulong)window, TopWindows.Title(window), name, locator,
                IsMinimised(window) ? WindowPlace.Minimized : IsCloaked((HWND)window) ? WindowPlace.OnAnotherDesktop : WindowPlace.Here);
        }).ToArray();
    }

    /// <summary>Whether <paramref name="window"/> is one of Ferrolight's own, such as Settings.</summary>
    private static bool IsOwn(nint window)
    {
        uint process;
        PInvoke.GetWindowThreadProcessId((HWND)window, &process);
        return process == (uint)Environment.ProcessId;
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
    private static BOOL Add(HWND window, LPARAM found)
    {
        ((List<nint>)GCHandle.FromIntPtr(found).Target!).Add(window);
        return true;
    }

    /// <summary>Whether <paramref name="handle"/> is a window a person can switch to: not once it is closed, or its app hid it in place of closing it.</summary>
    public static bool IsOpen(nint handle)
    {
        var window = (HWND)handle;
        if (!PInvoke.IsWindowVisible(window) || window == PInvoke.GetShellWindow())
        {
            return false;
        }
        var style = (WINDOW_EX_STYLE)PInvoke.GetWindowLong(window, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE);
        return AppWindowRules.IsSwitchedTo(
                isTool: style.HasFlag(WINDOW_EX_STYLE.WS_EX_TOOLWINDOW), asksForButton: style.HasFlag(WINDOW_EX_STYLE.WS_EX_APPWINDOW),
                isOwned: !PInvoke.GetWindow(window, GET_WINDOW_CMD.GW_OWNER).IsNull, takesNoKeys: style.HasFlag(WINDOW_EX_STYLE.WS_EX_NOACTIVATE))
            && (!IsCloaked(window) || IsOnAnotherDesktop(window));
    }

    /// <summary>Whether Windows hides the window though it calls it visible: one on another virtual desktop, or of a Store app that was suspended or started ahead of time.</summary>
    private static bool IsCloaked(HWND window)
    {
        uint cloaked = 0;
        return PInvoke.DwmGetWindowAttribute(window, DWMWINDOWATTRIBUTE.DWMWA_CLOAKED, &cloaked, sizeof(uint)).Succeeded && cloaked != 0;
    }

    private static bool IsOnAnotherDesktop(HWND window)
    {
        IVirtualDesktopManager* desktops = null;
        var id = typeof(VirtualDesktopManager).GUID;
        var iid = IVirtualDesktopManager.IID_Guid;
        if (PInvoke.CoCreateInstance(&id, null, CLSCTX.CLSCTX_INPROC_SERVER, &iid, (void**)&desktops).Failed)
        {
            return false;
        }
        try
        {
            BOOL here;
            desktops->IsWindowOnCurrentVirtualDesktop(window, &here);
            Guid desktop;
            desktops->GetWindowDesktopId(window, &desktop);
            return !here && desktop != Guid.Empty;
        }
        catch (COMException)
        {
            // It is on none.
            return false;
        }
        finally
        {
            desktops->Release();
        }
    }

    /// <summary>What Windows says of the app <paramref name="window"/> is of.</summary>
    public static WindowOwner OwnerOf(nint window) =>
        new(AumidOf((HWND)window), ForegroundApp.ProcessAumid(window), ForegroundApp.ProgramPath(window));

    /// <summary>The AppUserModelID set on the window; null when none is.</summary>
    private static string? AumidOf(HWND window)
    {
        IPropertyStore* store = null;
        var iid = IPropertyStore.IID_Guid;
        if (PInvoke.SHGetPropertyStoreForWindow(window, &iid, (void**)&store).Failed)
        {
            return null;
        }
        PROPVARIANT value = default;
        try
        {
            var key = PInvoke.PKEY_AppUserModel_ID;
            store->GetValue(&key, &value);
            return value.vt == VARENUM.VT_LPWSTR && value.pwszVal.Value != null ? value.pwszVal.ToString() : null;
        }
        catch (COMException)
        {
            return null;
        }
        finally
        {
            PInvoke.PropVariantClear(ref value);
            store->Release();
        }
    }

    /// <summary>The window in front, or the one that owns it when that is a dialog; 0 if none is.</summary>
    public static nint Front => PInvoke.GetAncestor(PInvoke.GetForegroundWindow(), GET_ANCESTOR_FLAGS.GA_ROOTOWNER);

    /// <summary>The window of <see cref="All"/> the person is in while <paramref name="front"/> is in front; 0 if in none.</summary>
    public static nint Current(nint front) => AppWindowRules.Current(
        PInvoke.GetAncestor((HWND)front, GET_ANCESTOR_FLAGS.GA_ROOT), window => PInvoke.GetWindow((HWND)window, GET_WINDOW_CMD.GW_OWNER), IsOpen);

    /// <summary>
    /// Brings <paramref name="window"/> to the front, or the dialog it has open, as
    /// clicking it in the taskbar does, and restores it if it is minimised. An app run
    /// as administrator allows it too. False if Windows refused.
    /// </summary>
    public static bool BringToFront(nint window)
    {
        var handle = (HWND)window;
        // The dialog it waits for takes the keyboard in its place; another window it owns that is listed beside it does not.
        var popup = PInvoke.GetLastActivePopup(handle);
        var target = PInvoke.IsWindowEnabled(handle) && IsOpen(popup) ? handle : popup;
        // Asked of the window's own thread, so an app that does not answer holds up nothing here.
        return (!PInvoke.IsIconic(handle) || PInvoke.ShowWindowAsync(handle, SHOW_WINDOW_CMD.SW_RESTORE))
            && PInvoke.SetForegroundWindow(target);
    }

    /// <summary>Minimises <paramref name="window"/>. False if Windows refused.</summary>
    public static bool Minimise(nint window) => PInvoke.ShowWindowAsync((HWND)window, SHOW_WINDOW_CMD.SW_MINIMIZE);

    /// <summary>Asks the app of <paramref name="window"/> to close it, as the cross in its corner does, so the app can ask first. False if Windows refused.</summary>
    public static bool Close(nint window) => PInvoke.PostMessage((HWND)window, PInvoke.WM_CLOSE, default, default);

    /// <summary>Whether <paramref name="window"/> is minimised.</summary>
    public static bool IsMinimised(nint window) => PInvoke.IsIconic((HWND)window);
}
