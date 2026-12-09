using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>Windows' own folder picker, for choosing a folder to index or leave out; nothing else reads the disk for it.</summary>
public static unsafe class FolderPicker
{
    /// <summary>The ERROR_CANCELLED HRESULT the dialog gives when the person cancels it.</summary>
    private const int Cancelled = unchecked((int)0x800704C7);

    /// <summary>
    /// Shows the folder picker over the window <paramref name="owner"/>, titled
    /// <paramref name="title"/>, starting in <paramref name="start"/> when it is a
    /// folder, and gives the folder chosen; null when cancelled or when Windows
    /// could not show it. Called on a thread in a single-threaded apartment, as
    /// the interface's is.
    /// </summary>
    public static string? Pick(nint owner, string title, string? start = null)
    {
        IFileOpenDialog* dialog = null;
        if (FileOpenDialog.CreateInstance(out dialog).Failed)
        {
            return null;
        }
        try
        {
            Configure(dialog, title, start);
            try
            {
                dialog->Show((HWND)owner);
            }
            catch (COMException exception) when (exception.HResult == Cancelled)
            {
                return null;
            }
            IShellItem* chosen = null;
            dialog->GetResult(&chosen);
            try
            {
                chosen->GetDisplayName(SIGDN.SIGDN_FILESYSPATH, out var path);
                try
                {
                    return path.ToString();
                }
                finally
                {
                    PInvoke.CoTaskMemFree(path.Value);
                }
            }
            finally
            {
                chosen->Release();
            }
        }
        catch (COMException exception)
        {
            Log.Error($"Windows' folder picker failed (0x{exception.HResult:X8}).");
            return null;
        }
        finally
        {
            dialog->Release();
        }
    }

    /// <summary>Makes a folder picker as <see cref="Pick"/> shows it, without showing it; for the tests. False if Windows could not.</summary>
    public static bool CanMake(string title, string? start)
    {
        IFileOpenDialog* dialog = null;
        if (FileOpenDialog.CreateInstance(out dialog).Failed)
        {
            return false;
        }
        try
        {
            Configure(dialog, title, start);
            return true;
        }
        finally
        {
            dialog->Release();
        }
    }

    /// <summary>Folders only, on the disk, that exist; with its title, and starting in <paramref name="start"/> if it is a folder.</summary>
    private static void Configure(IFileOpenDialog* dialog, string title, string? start)
    {
        FILEOPENDIALOGOPTIONS options;
        dialog->GetOptions(&options);
        dialog->SetOptions(options | FILEOPENDIALOGOPTIONS.FOS_PICKFOLDERS | FILEOPENDIALOGOPTIONS.FOS_FORCEFILESYSTEM | FILEOPENDIALOGOPTIONS.FOS_PATHMUSTEXIST);
        dialog->SetTitle(title);
        if (start is not null && Directory.Exists(start))
        {
            IShellItem* folder = null;
            var id = IShellItem.IID_Guid;
            fixed (char* path = start)
            {
                if (PInvoke.SHCreateItemFromParsingName(path, null, &id, (void**)&folder).Succeeded)
                {
                    dialog->SetFolder(folder);
                    folder->Release();
                }
            }
        }
    }
}
