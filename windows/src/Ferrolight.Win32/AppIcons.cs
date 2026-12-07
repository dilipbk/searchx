using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Gdi;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>An app's icon: <see cref="Width"/> by <see cref="Height"/> pixels of top-down BGRA with premultiplied alpha.</summary>
public sealed record AppIcon(byte[] Bgra, int Width, int Height);

/// <summary>
/// The icons Start shows for apps, fetched on a thread of their own (Windows
/// says an icon is never extracted on the thread that draws) and kept, at most
/// <see cref="Capacity"/> of them, by locator and size. Rows ask for the icons
/// they show; each one fetched is announced by <see cref="Loaded"/>, on the icon
/// thread. While nothing is asked, the thread waits and uses no processor.
/// </summary>
public sealed unsafe class AppIcons : IDisposable
{
    /// <summary>The most icons kept: a few screens of rows, as on the Mac.</summary>
    public const int Capacity = 256;

    private readonly LruCache<(string Locator, int Size), AppIcon?> _cache = new(Capacity);
    private readonly BlockingCollection<(string Locator, int Size)> _queue = new();
    private readonly HashSet<(string, int)> _pending = [];
    private readonly Lock _lock = new();
    private readonly Thread _thread;

    public AppIcons()
    {
        _thread = new Thread(Run) { IsBackground = true, Name = "Ferrolight icons" };
        _thread.SetApartmentState(ApartmentState.STA);
        _thread.Start();
    }

    /// <summary>The Windows ID of the icon thread, once started, to tell its processor time apart.</summary>
    public uint ThreadId { get; private set; }

    /// <summary>An icon was fetched, or found missing (null): its locator, size and pixels. Raised on the icon thread.</summary>
    public event Action<string, int, AppIcon?>? Loaded;

    /// <summary>The icon of the app at <paramref name="locator"/> at <paramref name="size"/> pixels, if fetched already; null inside means it has none.</summary>
    public bool TryGet(string locator, int size, out AppIcon? icon) => _cache.TryGet((locator, size), out icon);

    /// <summary>Asks for the icon to be fetched, unless it is already being fetched. Any thread.</summary>
    public void Request(string locator, int size)
    {
        lock (_lock)
        {
            if (!_pending.Add((locator, size)))
            {
                return;
            }
        }
        _queue.Add((locator, size));
    }

    /// <summary>Forgets every icon kept, as when the list of apps was read again and an app may have changed its icon.</summary>
    public void Clear() => _cache.Clear();

    public void Dispose() => _queue.CompleteAdding();

    private void Run()
    {
        ThreadId = PInvoke.GetCurrentThreadId();
        foreach (var (locator, size) in _queue.GetConsumingEnumerable())
        {
            AppIcon? icon = null;
            try
            {
                icon = Load(locator, size);
            }
            catch (Exception)
            {
                // An app without an icon Windows can draw keeps the row's glyph.
            }
            _cache.Set((locator, size), icon);
            lock (_lock)
            {
                _pending.Remove((locator, size));
            }
            Loaded?.Invoke(locator, size, icon);
        }
    }

    /// <summary>
    /// The icon Start shows for the app with AppUserModelID <paramref name="locator"/>,
    /// fitted to <paramref name="size"/> pixels square; null if Windows has none.
    /// Call on a thread in a single-threaded apartment.
    /// </summary>
    public static AppIcon? Load(string locator, int size)
    {
        IShellItemImageFactory* factory = null;
        var iid = IShellItemImageFactory.IID_Guid;
        fixed (char* name = AppLocator.OpenAddress(locator))
        {
            if (PInvoke.SHCreateItemFromParsingName(name, null, &iid, (void**)&factory).Failed)
            {
                return null;
            }
        }
        try
        {
            factory->GetImage(new SIZE(size, size), SIIGBF.SIIGBF_ICONONLY, out var bitmap);
            using (bitmap)
            {
                return Pixels(bitmap);
            }
        }
        finally
        {
            factory->Release();
        }
    }

    /// <summary>The bitmap's pixels as top-down, premultiplied BGRA.</summary>
    private static AppIcon? Pixels(DeleteObjectHBITMAPSafeHandle bitmap)
    {
        BITMAP description = default;
        if (PInvoke.GetObject(bitmap, MemoryMarshal.AsBytes(new Span<BITMAP>(ref description))) == 0 || description.bmWidth <= 0)
        {
            return null;
        }
        var width = description.bmWidth;
        var height = Math.Abs(description.bmHeight);
        var info = new BITMAPINFO();
        info.bmiHeader.biSize = (uint)sizeof(BITMAPINFOHEADER);
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height; // negative: top row first
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = 0; // BI_RGB
        var pixels = new byte[width * height * 4];
        var screen = PInvoke.GetDC(HWND.Null);
        try
        {
            fixed (byte* start = pixels)
            {
                if (PInvoke.GetDIBits(screen, bitmap, 0, (uint)height, start, &info, DIB_USAGE.DIB_RGB_COLORS) != height)
                {
                    return null;
                }
            }
        }
        finally
        {
            PInvoke.ReleaseDC(HWND.Null, screen);
        }
        IconPixels.Normalise(pixels);
        return new AppIcon(pixels, width, height);
    }
}
