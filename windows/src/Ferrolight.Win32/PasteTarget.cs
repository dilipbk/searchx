using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// A window of Windows' own rich edit control, as WordPad had, for the
/// self-check to paste clipboard entries into: it takes plain text and rich
/// text, and says what it holds and whether all of it is bold. Made and
/// handled on the thread that draws the interface.
/// </summary>
public sealed unsafe class PasteTarget : IDisposable
{
    private const string ClassName = "RICHEDIT50W";
    private const uint EM_SETSEL = 0x00B1;
    private const uint EM_GETCHARFORMAT = 0x0400 + 58;
    private const nuint SCF_SELECTION = 1;
    private const uint CFM_BOLD = 1;
    private const uint CFE_BOLD = 1;
    private const uint ES_MULTILINE = 0x0004;

    private HWND _hwnd;

    /// <summary>Makes the window and shows it; <see cref="Handle"/> is 0 if Windows would not make it.</summary>
    public PasteTarget(string title)
    {
        fixed (char* library = "Msftedit.dll")
        {
            if (LoadLibraryW(library) == 0)
            {
                Log.Error($"the rich edit control's library could not be loaded (error {Marshal.GetLastPInvokeError()}).");
                return;
            }
        }
        var instance = PInvoke.GetModuleHandle((PCWSTR)null);
        fixed (char* className = ClassName)
        fixed (char* name = title)
        {
            _hwnd = PInvoke.CreateWindowEx(
                0, className, name, WINDOW_STYLE.WS_OVERLAPPEDWINDOW | WINDOW_STYLE.WS_VISIBLE | (WINDOW_STYLE)ES_MULTILINE,
                200, 200, 480, 240, HWND.Null, HMENU.Null, (HINSTANCE)instance.Value, null);
        }
        if (_hwnd.IsNull)
        {
            Log.Error($"the rich edit window could not be made (error {Marshal.GetLastPInvokeError()}).");
        }
    }

    /// <summary>The window's handle; 0 if it could not be made.</summary>
    public nint Handle => _hwnd;

    /// <summary>The text the window holds.</summary>
    public string Text => _hwnd.IsNull ? "" : TopWindows.Title(_hwnd);

    /// <summary>Empties the window.</summary>
    public void Clear()
    {
        fixed (char* empty = "")
        {
            SetWindowTextW(_hwnd, empty);
        }
    }

    /// <summary>
    /// Whether all the text the window holds is bold. Only its characters are
    /// looked at, not the paragraph mark after them, which keeps the format the
    /// pasted text ended with ("\b0" in RTF) and would make it all read as mixed.
    /// </summary>
    public bool AllBold
    {
        get
        {
            var length = Text.TrimEnd().Length;
            if (length == 0)
            {
                return false;
            }
            PInvoke.SendMessage(_hwnd, EM_SETSEL, (WPARAM)0, (LPARAM)length);
            var format = new CharFormat { Size = (uint)sizeof(CharFormat) };
            PInvoke.SendMessage(_hwnd, EM_GETCHARFORMAT, (WPARAM)SCF_SELECTION, (LPARAM)(nint)(&format));
            PInvoke.SendMessage(_hwnd, EM_SETSEL, (WPARAM)0, (LPARAM)0);
            return (format.Mask & CFM_BOLD) != 0 && (format.Effects & CFE_BOLD) != 0;
        }
    }

    public void Dispose()
    {
        if (!_hwnd.IsNull)
        {
            PInvoke.DestroyWindow(_hwnd);
            _hwnd = HWND.Null;
        }
    }

    /// <summary>CHARFORMATW, as the rich edit control fills it.</summary>
    [StructLayout(LayoutKind.Sequential)]
    private struct CharFormat
    {
        public uint Size;
        public uint Mask;
        public uint Effects;
        public int Height;
        public int Offset;
        public uint TextColor;
        public byte CharSet;
        public byte PitchAndFamily;
        public fixed char FaceName[32];
    }

    [DllImport("kernel32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern nint LoadLibraryW(char* name);

    [DllImport("user32.dll", ExactSpelling = true, SetLastError = true)]
    private static extern int SetWindowTextW(HWND window, char* text);
}
