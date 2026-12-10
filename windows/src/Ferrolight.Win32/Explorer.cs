using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>Reveal in File Explorer (Ctrl+Enter): a file, folder or program shown selected in its folder's window.</summary>
public static unsafe class Explorer
{
    /// <summary>
    /// Opens the folder that holds <paramref name="path"/> in File Explorer, with it
    /// selected, as Explorer's own "Open file location" does. A path that is no
    /// longer there is not handed to Windows: it returns <see cref="Opener.Gone"/>,
    /// as opening it would. Explorer is started by Windows, so while Ferrolight
    /// still has the foreground it lets any process take it. Returns 0 once
    /// Windows took it, or the HRESULT.
    /// </summary>
    public static int Reveal(string path)
    {
        if (!Path.Exists(path))
        {
            return Opener.Gone;
        }
        var item = PInvoke.ILCreateFromPath(path);
        if (item == null)
        {
            // The path is there, so this is the shell's failure, not the path gone: E_FAIL.
            return unchecked((int)0x80004005);
        }
        try
        {
            PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
            return PInvoke.SHOpenFolderAndSelectItems(item, 0, null, 0).Value;
        }
        finally
        {
            PInvoke.ILFree(item);
        }
    }
}
