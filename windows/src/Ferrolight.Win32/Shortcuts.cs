using Windows.Win32;
using Windows.Win32.System.Com;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Makes a shortcut, as an installer does. The self-check uses it to see a new
/// app appear; the tests, to see which icon a shortcut is drawn with.
/// </summary>
public static unsafe class Shortcuts
{
    /// <summary>
    /// Saves a shortcut at <paramref name="path"/> (a .lnk file) that starts
    /// <paramref name="target"/>, drawn with icon <paramref name="iconIndex"/> of
    /// <paramref name="iconFile"/> if one is named. Call on a thread in a
    /// single-threaded apartment.
    /// </summary>
    public static void Create(string path, string target, string? iconFile = null, int iconIndex = 0)
    {
        PInvoke.CoCreateInstance<IShellLinkW>(typeof(ShellLink).GUID, null, CLSCTX.CLSCTX_INPROC_SERVER, out var link).ThrowOnFailure();
        try
        {
            link->SetPath(target);
            if (iconFile is not null)
            {
                link->SetIconLocation(iconFile, iconIndex);
            }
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
