using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// A hidden window that receives the hotkey and the notification-area icon's
/// messages on the thread that created it, the one that draws the interface.
/// It is a top-level window that is never shown, not a message-only one, because
/// only top-level windows hear "TaskbarCreated", sent when Explorer restarts and
/// every notification-area icon has to be added again.
/// </summary>
public sealed unsafe class MessageWindow : IDisposable
{
    /// <summary>The window's class, by which a second Ferrolight finds the first (see <see cref="SingleInstance"/>).</summary>
    internal const string ClassName = "FerrolightMessages";
    private static MessageWindow? s_instance;
    private const int ErrorClassAlreadyExists = 1410;

    private readonly Func<uint, nuint, nint, bool> _handler;
    private HWND _hwnd;

    /// <summary>
    /// Creates the window. <paramref name="handler"/> gets each message, with its
    /// wParam and lParam, and returns true when it handled it.
    /// </summary>
    public MessageWindow(Func<uint, nuint, nint, bool> handler)
    {
        if (s_instance is not null)
        {
            throw new InvalidOperationException("Only one message window is made.");
        }
        _handler = handler;
        s_instance = this;
        var instance = PInvoke.GetModuleHandle((PCWSTR)null);
        fixed (char* className = ClassName)
        {
            var windowClass = new WNDCLASSEXW
            {
                cbSize = (uint)sizeof(WNDCLASSEXW),
                lpfnWndProc = &WindowProcedure,
                hInstance = (HINSTANCE)instance.Value,
                lpszClassName = className,
            };
            // Registered already by an earlier window of this process, as the tests make one after another.
            if (PInvoke.RegisterClassEx(&windowClass) == 0 && Marshal.GetLastPInvokeError() != ErrorClassAlreadyExists)
            {
                s_instance = null;
                throw new InvalidOperationException($"The message window's class could not be registered (error {Marshal.GetLastPInvokeError()}).");
            }
            _hwnd = PInvoke.CreateWindowEx(
                WINDOW_EX_STYLE.WS_EX_TOOLWINDOW, className, null, WINDOW_STYLE.WS_POPUP,
                0, 0, 0, 0, HWND.Null, HMENU.Null, (HINSTANCE)instance.Value, null);
        }
        if (_hwnd.IsNull)
        {
            s_instance = null;
            throw new InvalidOperationException($"The message window could not be made (error {Marshal.GetLastPInvokeError()}).");
        }
    }

    /// <summary>The window's handle.</summary>
    public nint Handle => _hwnd;

    public void Dispose()
    {
        if (!_hwnd.IsNull)
        {
            PInvoke.DestroyWindow(_hwnd);
            _hwnd = HWND.Null;
        }
        s_instance = null;
    }

    [UnmanagedCallersOnly(CallConvs = [typeof(CallConvStdcall)])]
    private static LRESULT WindowProcedure(HWND hwnd, uint message, WPARAM wParam, LPARAM lParam)
    {
        try
        {
            if (s_instance is { } window && window._hwnd == hwnd && window._handler(message, wParam.Value, lParam.Value))
            {
                return (LRESULT)0;
            }
        }
        catch (Exception exception)
        {
            // Nothing may cross back into Windows; the message is left to the default handling.
            Log.Error($"handling window message {message:X} failed: {exception}");
        }
        return PInvoke.DefWindowProc(hwnd, message, wParam, lParam);
    }
}
