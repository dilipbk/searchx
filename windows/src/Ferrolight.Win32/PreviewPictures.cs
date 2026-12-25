using System.Collections.Concurrent;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Storage.FileSystem;
using Windows.Win32.UI.Shell;
using Windows.Win32.UI.Shell.Common;

namespace Ferrolight.Win32;

/// <summary>
/// What Windows gives the Preview (ADR 0012): the picture File Explorer would
/// show of a file, and what it calls a file's type. Only a file the core said
/// gets a picture is ever asked for one: never a file not downloaded from a
/// cloud folder, nor one on another computer.
/// </summary>
public static unsafe class PreviewPictures
{
    /// <summary>
    /// The picture Windows makes of the file at <paramref name="path"/>, fitting
    /// <paramref name="width"/> by <paramref name="height"/> pixels; null when it
    /// has none, never its icon. Made by <c>IShellItemImageFactory</c>, as icons
    /// are, through the system's cache of pictures; call it on a thread in a
    /// single-threaded apartment. It cannot be cancelled once asked.
    /// </summary>
    public static BgraImage? Make(string path, int width, int height)
    {
        IShellItemImageFactory* factory = null;
        var iid = IShellItemImageFactory.IID_Guid;
        fixed (char* text = path)
        {
            if (PInvoke.SHCreateItemFromParsingName(text, null, &iid, (void**)&factory).Failed)
            {
                return null;
            }
        }
        try
        {
            // A thumbnail only: where Windows has none it fails, rather than give the icon.
            factory->GetImage(new SIZE(width, height), SIIGBF.SIIGBF_THUMBNAILONLY, out var bitmap);
            using (bitmap)
            {
                return Icons.Pixels(bitmap) is { } image ? new BgraImage(image.Bgra, image.Width, image.Height) : null;
            }
        }
        catch (System.Runtime.InteropServices.COMException)
        {
            return null;
        }
        finally
        {
            factory->Release();
        }
    }

    /// <summary>Whether Windows takes a file named as <paramref name="path"/> is for an image. Told by its name alone: no file is looked at.</summary>
    public static bool IsImage(string path)
    {
        PERCEIVED type;
        uint source;
        fixed (char* extension = IconKey.Extension(path))
        {
            return PInvoke.AssocGetPerceivedType(extension, &type, &source, null).Succeeded && type == PERCEIVED.PERCEIVED_TYPE_IMAGE;
        }
    }

    /// <summary>
    /// What File Explorer calls the type of a file named as <paramref name="path"/>
    /// is, such as "PNG File", or of a folder ("File folder"); null if Windows
    /// does not say. Told by its name alone: no file is looked at.
    /// </summary>
    public static string? TypeName(string path, bool isFolder)
    {
        var info = default(SHFILEINFOW);
        var name = isFolder ? "folder" : "file" + IconKey.Extension(path);
        var attributes = isFolder ? FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_DIRECTORY : FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_NORMAL;
        fixed (char* text = name)
        {
            if (PInvoke.SHGetFileInfo(text, attributes, &info, (uint)sizeof(SHFILEINFOW),
                SHGFI_FLAGS.SHGFI_USEFILEATTRIBUTES | SHGFI_FLAGS.SHGFI_TYPENAME) == 0)
            {
                return null;
            }
        }
        var typeName = info.szTypeName.ToString();
        return typeName.Length > 0 ? typeName : null;
    }
}

/// <summary>
/// A thread of its own in a single-threaded apartment, as the shell needs, that
/// runs what it is given one at a time, in order; while given nothing, it waits
/// and uses no processor. For the Preview's reads and pictures.
/// </summary>
public sealed class StaWorker : IDisposable
{
    private readonly BlockingCollection<Action> _queue = new();

    /// <summary>Starts the thread, named <paramref name="name"/>.</summary>
    public StaWorker(string name)
    {
        var thread = new Thread(Run) { IsBackground = true, Name = name };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
    }

    /// <summary>The Windows ID of the thread, once started, to tell its processor time apart.</summary>
    public uint ThreadId { get; private set; }

    /// <summary>Runs <paramref name="work"/> on the thread, after what it was given before. Any thread.</summary>
    public void Run(Action work)
    {
        try
        {
            _queue.Add(work);
        }
        catch (InvalidOperationException)
        {
            // Quitting: nothing more is run.
        }
    }

    public void Dispose() => _queue.CompleteAdding();

    private void Run()
    {
        ThreadId = PInvoke.GetCurrentThreadId();
        foreach (var work in _queue.GetConsumingEnumerable())
        {
            try
            {
                work();
            }
            catch (Exception failure)
            {
                Log.Error($"the Preview's work failed: {failure.Message}");
            }
        }
    }
}
