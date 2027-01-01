using System.Text;
using Ferrolight.Boundary.Interop;

namespace Ferrolight.Boundary;

/// <summary>Where an open window is: a FERROLIGHT_WINDOW_ code.</summary>
public enum WindowPlace : uint
{
    /// <summary>On the desktop in sight.</summary>
    Here = Native.FERROLIGHT_WINDOW_HERE,
    Minimized = Native.FERROLIGHT_WINDOW_MINIMIZED,
    OnAnotherDesktop = Native.FERROLIGHT_WINDOW_ON_ANOTHER_DESKTOP,
}

/// <summary>
/// An open window of another app, as the core takes it (ADR 0022): its handle, never 0, its
/// title, which is never logged or kept, its app's name, where the app's icon is, and where
/// it is itself.
/// </summary>
public sealed record OpenWindow(ulong Id, string Title, string AppName, string App, WindowPlace Place = WindowPlace.Here);

/// <summary>The open windows (ADR 0022), which the core finds and orders, in memory alone.</summary>
public sealed unsafe partial class Core
{
    /// <summary>
    /// Replaces the open windows by <paramref name="windows"/>, front to back as Windows has
    /// them, those of every virtual desktop in one order, with
    /// <paramref name="current"/> the id of the one the person is in; 0 when they are in none.
    /// False, changing nothing, if the core cannot take them.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetWindows(IReadOnlyList<OpenWindow> windows, ulong current = 0)
    {
        // Every text, as UTF-8, in one buffer the windows point into.
        var texts = windows.SelectMany(window => new[] { window.Title, window.AppName, window.App }).Select(Encoding.UTF8.GetBytes).ToArray();
        var native = new FerrolightWindow[windows.Count];
        using var core = Hold();
        fixed (byte* start = texts.SelectMany(text => text).ToArray())
        fixed (FerrolightWindow* first = native)
        {
            var at = start;
            for (var i = 0; i < native.Length; i++)
            {
                var (title, appName, app) = (texts[3 * i].Length, texts[3 * i + 1].Length, texts[3 * i + 2].Length);
                native[i] = new FerrolightWindow
                {
                    id = windows[i].Id,
                    title = at,
                    title_len = (nuint)title,
                    app_name = at + title,
                    app_name_len = (nuint)appName,
                    app = at + title + appName,
                    app_len = (nuint)app,
                    place = (uint)windows[i].Place,
                };
                at += title + appName + app;
            }
            return Native.ferrolight_core_set_windows(core.Pointer, first, (nuint)native.Length, current, across_desktops: true);
        }
    }
}
