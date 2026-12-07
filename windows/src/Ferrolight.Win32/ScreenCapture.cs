using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Gdi;

namespace Ferrolight.Win32;

/// <summary>
/// Copies part of the screen as Windows composited it, backdrop and corners
/// included: the snapshot mode's pictures of the real window and of the
/// notification-area menu.
/// </summary>
public static unsafe class ScreenCapture
{
    /// <summary>The pixels of <paramref name="area"/> on screen.</summary>
    public static BgraImage Capture(PixelRect area)
    {
        var screen = PInvoke.GetDC(HWND.Null);
        var memory = PInvoke.CreateCompatibleDC(screen);
        var bitmap = PInvoke.CreateCompatibleBitmap(screen, area.Width, area.Height);
        var previous = PInvoke.SelectObject(memory, (HGDIOBJ)bitmap.Value);
        var selected = true;
        try
        {
            // CAPTUREBLT includes layered windows, as the panel's backdrop and the menu are drawn.
            if (!PInvoke.BitBlt(memory, 0, 0, area.Width, area.Height, screen, area.X, area.Y, ROP_CODE.SRCCOPY | ROP_CODE.CAPTUREBLT))
            {
                throw new InvalidOperationException("The screen could not be copied.");
            }
            // GetDIBits needs the bitmap out of the device context.
            PInvoke.SelectObject(memory, previous);
            selected = false;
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
                if (PInvoke.GetDIBits(memory, bitmap, 0, (uint)area.Height, start, &info, DIB_USAGE.DIB_RGB_COLORS) == 0)
                {
                    throw new InvalidOperationException("The copied screen could not be read.");
                }
            }
            // GDI leaves alpha unset; what is on screen is opaque.
            for (var i = 3; i < pixels.Length; i += 4)
            {
                pixels[i] = 255;
            }
            return new BgraImage(pixels, area.Width, area.Height);
        }
        finally
        {
            if (selected)
            {
                PInvoke.SelectObject(memory, previous);
            }
            PInvoke.DeleteObject((HGDIOBJ)bitmap.Value);
            PInvoke.DeleteDC(memory);
            PInvoke.ReleaseDC(HWND.Null, screen);
        }
    }
}
