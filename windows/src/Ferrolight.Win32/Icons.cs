using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Gdi;
using Windows.Win32.Storage.FileSystem;
using Windows.Win32.UI.Controls;
using Windows.Win32.UI.Shell;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>An icon: <see cref="Width"/> by <see cref="Height"/> pixels of top-down BGRA with premultiplied alpha.</summary>
public sealed record IconImage(byte[] Bgra, int Width, int Height);

/// <summary>
/// The icons Results show, fetched on a thread of their own (Windows says an icon
/// is never extracted on the thread that draws) and kept, at most
/// <see cref="Capacity"/> of them, by <see cref="IconKey"/> and size:
/// <list type="bullet">
/// <item>an app's, as Start shows it;</item>
/// <item>a file type's, as Explorer shows every file of that type, fetched
/// with <c>SHGetFileInfo</c> told not to touch any file, so no cloud file is
/// ever downloaded for it;</item>
/// <item>the folder icon;</item>
/// <item>the icon of a file that carries its own (a program, a shortcut, an
/// icon) or of one of the person's own folders, from the file itself, unless
/// reading it could reach another computer or fetch a cloud file, which shows
/// its type's instead (<see cref="IconFiles"/>).</item>
/// </list>
/// The panel asks for the icons its Results show; each one fetched is announced by
/// <see cref="Loaded"/>, on the icon thread. Where there was none, or fetching
/// it failed, that is kept only for a minute, then the icon is fetched again
/// when next asked for (<see cref="IconCache{TKey, TImage}"/>); a failure is
/// logged the first time for each icon. While nothing is asked, the thread
/// waits and uses no processor.
/// </summary>
public sealed unsafe class Icons : IDisposable
{
    /// <summary>The most icons kept: a few screens of rows, and every file type among them.</summary>
    public const int Capacity = 512;

    private readonly IconCache<(IconKey Key, int Size), IconImage> _cache = new(Capacity);
    private readonly BlockingCollection<(IconKey Key, int Size)> _queue = new();
    private readonly HashSet<(IconKey, int)> _pending = [];
    private readonly Lock _lock = new();
    private readonly Thread _thread;

    public Icons()
    {
        _thread = new Thread(Run) { IsBackground = true, Name = "Ferrolight icons" };
        _thread.SetApartmentState(ApartmentState.STA);
        _thread.Start();
    }

    /// <summary>The Windows ID of the icon thread, once started, to tell its processor time apart.</summary>
    public uint ThreadId { get; private set; }

    /// <summary>An icon was fetched, or found missing (null): its key, size and pixels. Raised on the icon thread.</summary>
    public event Action<IconKey, int, IconImage?>? Loaded;

    /// <summary>
    /// The icon for <paramref name="key"/> at <paramref name="size"/> pixels, if fetched already; null
    /// inside means there was none lately. False when it is to be asked for with <see cref="Request"/>.
    /// </summary>
    public bool TryGet(IconKey key, int size, out IconImage? icon) => _cache.TryGet((key, size), Environment.TickCount64, out icon);

    /// <summary>Asks for the icon to be fetched, unless it is already being fetched. Any thread.</summary>
    public void Request(IconKey key, int size)
    {
        lock (_lock)
        {
            if (!_pending.Add((key, size)))
            {
                return;
            }
        }
        _queue.Add((key, size));
    }

    public void Dispose() => _queue.CompleteAdding();

    private void Run()
    {
        ThreadId = PInvoke.GetCurrentThreadId();
        foreach (var (key, size) in _queue.GetConsumingEnumerable())
        {
            IconImage? icon = null;
            try
            {
                icon = Load(key, size);
            }
            catch (Exception failure)
            {
                // The row keeps its glyph, and the icon is fetched again when next asked for after a while.
                if (_cache.FirstFailure((key, size)))
                {
                    Log.Error($"the {key.Source} icon for \"{key.Value}\" at {size} pixels could not be fetched: {failure.Message}");
                }
            }
            _cache.Set((key, size), icon, Environment.TickCount64);
            lock (_lock)
            {
                _pending.Remove((key, size));
            }
            Loaded?.Invoke(key, size, icon);
        }
    }

    /// <summary>
    /// The icon for <paramref name="key"/>, fitted to <paramref name="size"/> pixels
    /// square; null if Windows has none. Call on a thread in a single-threaded apartment.
    /// </summary>
    public static IconImage? Load(IconKey key, int size) => key.Source switch
    {
        IconSource.App => FromShellItem(AppLocator.OpenAddress(key.Value), size),
        IconSource.FileType => OfType(IconKey.Extension("x" + key.Value), isFolder: false, size),
        IconSource.Folder => OfType("", isFolder: true, size),
        IconSource.OwnIcon => OwnIcon(key.Value, size),
        _ => null,
    };

    /// <summary>
    /// The icon of the file or folder at <paramref name="path"/> itself, read only
    /// where that reaches no other computer and fetches no cloud file (see
    /// <see cref="IconFiles"/>); otherwise the icon of its type. A shortcut is read
    /// for its icon file and target first, and drawn with its own icon only when
    /// both of those rules hold for the file Windows would draw it from.
    /// </summary>
    private static IconImage? OwnIcon(string path, int size)
    {
        // A key for an own icon is a file of a type that carries one, or one of the person's own folders.
        var extension = IconKey.Extension(path);
        var carriesOwn = IconKey.OwnIconTypes.Contains(extension, StringComparer.OrdinalIgnoreCase);
        var ofType = carriesOwn ? IconKey.FileType(extension) : IconKey.Folder;
        if (!IconFiles.IsWholeLocal(path, out var isFolder))
        {
            return Load(ofType, size);
        }
        if (!isFolder && !carriesOwn)
        {
            // Any other file, such as a .url, is drawn by a handler that can name an icon anywhere.
            return Load(IconKey.FileType(extension), size);
        }
        if (!isFolder && extension == ".lnk" && IconFiles.Shortcut(path) is var instead && instead != IconKey.OwnIcon(path))
        {
            return Load(instead, size);
        }
        return FromShellItem(path, size) ?? Load(isFolder ? IconKey.Folder : IconKey.FileType(extension), size);
    }

    /// <summary>The icon of the shell item Windows parses <paramref name="name"/> as.</summary>
    private static IconImage? FromShellItem(string name, int size)
    {
        IShellItemImageFactory* factory = null;
        var iid = IShellItemImageFactory.IID_Guid;
        fixed (char* text = name)
        {
            if (PInvoke.SHCreateItemFromParsingName(text, null, &iid, (void**)&factory).Failed)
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

    /// <summary>
    /// The icon Windows shows for every file with <paramref name="extension"/> ("" for
    /// none), or for a folder: <c>SHGetFileInfo</c> is told to act as if such a file
    /// existed and not to look at any, and the icon is drawn from the system's
    /// smallest list of icons at least <paramref name="size"/> pixels square.
    /// </summary>
    private static IconImage? OfType(string extension, bool isFolder, int size)
    {
        var info = default(SHFILEINFOW);
        var attributes = isFolder ? FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_DIRECTORY : FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_NORMAL;
        fixed (char* name = isFolder ? "folder" : "file" + extension)
        {
            if (PInvoke.SHGetFileInfo(name, attributes, &info, (uint)sizeof(SHFILEINFOW),
                SHGFI_FLAGS.SHGFI_USEFILEATTRIBUTES | SHGFI_FLAGS.SHGFI_SYSICONINDEX) == 0)
            {
                return null;
            }
        }
        var list = SystemImageList(size);
        if (list is null)
        {
            return null;
        }
        try
        {
            HICON icon;
            // ILD_TRANSPARENT; throws if Windows has no such icon.
            list->GetIcon(info.iIcon, 0x1, &icon);
            if (icon.IsNull)
            {
                return null;
            }
            try
            {
                return Drawn(icon, size);
            }
            finally
            {
                PInvoke.DestroyIcon(icon);
            }
        }
        finally
        {
            list->Release();
        }
    }

    /// <summary>The system's list of icons whose size is the smallest at least <paramref name="size"/>, or the largest.</summary>
    private static IImageList* SystemImageList(int size)
    {
        // SHIL_SMALL, SHIL_LARGE, SHIL_EXTRALARGE and SHIL_JUMBO: by size, smallest first.
        ReadOnlySpan<int> lists = [1, 0, 2, 4];
        var iid = IImageList.IID_Guid;
        IImageList* chosen = null;
        foreach (var which in lists)
        {
            IImageList* list = null;
            if (PInvoke.SHGetImageList(which, &iid, (void**)&list).Failed || list is null)
            {
                continue;
            }
            int width = 0, height = 0;
            try
            {
                list->GetIconSize(&width, &height);
            }
            catch (COMException)
            {
            }
            if (chosen is not null)
            {
                chosen->Release();
            }
            chosen = list;
            if (width >= size)
            {
                break;
            }
        }
        return chosen;
    }

    /// <summary>
    /// <paramref name="icon"/> drawn at <paramref name="size"/> pixels square, once on
    /// black and once on white, to tell how transparent each pixel is whatever kind
    /// of icon it is.
    /// </summary>
    private static IconImage? Drawn(HICON icon, int size)
    {
        var onBlack = DrawOn(icon, size, 0x00);
        var onWhite = DrawOn(icon, size, 0xFF);
        if (onBlack is null || onWhite is null)
        {
            return null;
        }
        return new IconImage(IconPixels.FromBlackAndWhite(onBlack, onWhite), size, size);
    }

    private static byte[]? DrawOn(HICON icon, int size, byte background)
    {
        var info = new BITMAPINFO();
        info.bmiHeader.biSize = (uint)sizeof(BITMAPINFOHEADER);
        info.bmiHeader.biWidth = size;
        info.bmiHeader.biHeight = -size; // negative: top row first
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = 0; // BI_RGB
        var dc = PInvoke.CreateCompatibleDC(HDC.Null);
        if (dc.IsNull)
        {
            return null;
        }
        try
        {
            void* bits;
            var bitmap = PInvoke.CreateDIBSection(dc, &info, DIB_USAGE.DIB_RGB_COLORS, &bits, HANDLE.Null, 0);
            if (bitmap.IsNull || bits is null)
            {
                return null;
            }
            try
            {
                var pixels = new Span<byte>(bits, size * size * 4);
                pixels.Fill(background);
                var old = PInvoke.SelectObject(dc, (HGDIOBJ)bitmap.Value);
                var drawn = PInvoke.DrawIconEx(dc, 0, 0, icon, size, size, 0, HBRUSH.Null, DI_FLAGS.DI_NORMAL);
                PInvoke.GdiFlush();
                PInvoke.SelectObject(dc, old);
                return drawn ? pixels.ToArray() : null;
            }
            finally
            {
                PInvoke.DeleteObject((HGDIOBJ)bitmap.Value);
            }
        }
        finally
        {
            PInvoke.DeleteDC(dc);
        }
    }

    /// <summary>The bitmap's pixels as top-down, premultiplied BGRA.</summary>
    private static IconImage? Pixels(DeleteObjectHBITMAPSafeHandle bitmap)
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
        return new IconImage(pixels, width, height);
    }
}
