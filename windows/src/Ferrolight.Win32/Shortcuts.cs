using Windows.Win32;
using Windows.Win32.System.Com;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>Makes a Start menu shortcut, as an installer does. The self-check uses it to see a new app appear.</summary>
public static unsafe class Shortcuts
{
    /// <summary>Saves a shortcut at <paramref name="path"/> (a .lnk file) that starts <paramref name="target"/>. Call on a thread in a single-threaded apartment.</summary>
    public static void Create(string path, string target)
    {
        PInvoke.CoCreateInstance<IShellLinkW>(typeof(ShellLink).GUID, null, CLSCTX.CLSCTX_INPROC_SERVER, out var link).ThrowOnFailure();
        try
        {
            link->SetPath(target);
            link->QueryInterface<IPersistFile>(out var file).ThrowOnFailure();
            try
            {
                file->Save(path, true);
            }
            finally
            {
                file->Release();
            }
        }
        finally
        {
            link->Release();
        }
    }
}
