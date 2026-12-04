using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Gdi;

namespace Ferrolight.Win32;

/// <summary>
/// Copies part of the screen as Windows composited it, backdrop and corners
/// included: the snapshot mode's one picture of the real window.
/// </summary>
public static unsafe class ScreenCapture
{
    /// <summary>The pixels of <paramref name="area"/> on screen, BGRA, top row first.</summary>
    public static byte[] Capture(PixelRect area)
    {
        var screen = PInvoke.GetDC(HWND.Null);
        var memory = PInvoke.CreateCompatibleDC(screen);
        var bitmap = PInvoke.CreateCompatibleBitmap(screen, area.Width, area.Height);
        var previous = PInvoke.SelectObject(memory, (HGDIOBJ)bitmap.Value);
        try
        {
            // CAPTUREBLT includes layered windows, as the panel's backdrop is drawn.
            if (!PInvoke.BitBlt(memory, 0, 0, area.Width, area.Height, screen, area.X, area.Y, ROP_CODE.SRCCOPY | ROP_CODE.CAPTUREBLT))
            {
                throw new InvalidOperationException("The screen could not be copied.");
            }
            var info = new BITMAPINFO();
            info.bmiHeader.biSize = (uint)sizeof(BITMAPINFOHEADER);
            info.bmiHeader.biWidth = area.Width;
            info.bmiHeader.biHeight = -area.Height; // top row first
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = 0; // BI_RGB
            var pixels = new byte[area.Width * area.Height * 4];
            fixed (byte* start = pixels)
            {
                PInvoke.SelectObject(memory, previous);
                if (PInvoke.GetDIBits(memory, bitmap, 0, (uint)area.Height, start, &info, DIB_USAGE.DIB_RGB_COLORS) == 0)
                {
                    throw new InvalidOperationException("The copied screen could not be read.");
                }
            }
            // GDI leaves alpha unset; the window is opaque where it was drawn.
            for (var i = 3; i < pixels.Length; i += 4)
            {
                pixels[i] = 255;
            }
            return pixels;
        }
        finally
        {
            PInvoke.DeleteObject((HGDIOBJ)bitmap.Value);
            PInvoke.DeleteDC(memory);
            PInvoke.ReleaseDC(HWND.Null, screen);
        }
    }
}
