using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Com;
using Windows.Win32.System.Com.StructuredStorage;
using Windows.Win32.System.Variant;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Start's app list, <c>shell:AppsFolder</c>: every app Start shows, desktop and
/// Store apps alike, with the names Start shows. Read on a thread in a
/// single-threaded apartment, as the shell's objects need.
/// </summary>
public static unsafe class AppsFolder
{
    /// <summary>The folder's parsing name. (SHGetKnownFolderItem refuses it: it is a virtual folder.)</summary>
    public const string ParsingName = "shell:AppsFolder";

    /// <summary>Reads the list on a new thread in a single-threaded apartment, for callers on any thread.</summary>
    public static Task<List<ShellApp>> ReadAsync()
    {
        var done = new TaskCompletionSource<List<ShellApp>>(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() =>
        {
            try
            {
                done.SetResult(Read());
            }
            catch (Exception exception)
            {
                done.SetException(exception);
            }
        })
        { IsBackground = true, Name = "Ferrolight apps (once)" };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return done.Task;
    }

    /// <summary>Every entry in Start's app list, in the shell's order. Entries that cannot be read are skipped. Call on a thread in a single-threaded apartment.</summary>
    public static List<ShellApp> Read()
    {
        var found = new List<ShellApp>();
        IShellItem* folder = null;
        IEnumShellItems* entries = null;
        try
        {
            var iid = IShellItem.IID_Guid;
            fixed (char* name = ParsingName)
            {
                PInvoke.SHCreateItemFromParsingName(name, null, &iid, (void**)&folder).ThrowOnFailure();
            }
            folder->BindToHandler(null, PInvoke.BHID_EnumItems, out entries);
            while (true)
            {
                IShellItem* entry = null;
                entries->Next(1, &entry, out var fetched);
                if (fetched == 0 || entry == null)
                {
                    break;
                }
                try
                {
                    if (ReadEntry(entry) is ShellApp app)
                    {
                        found.Add(app);
                    }
                }
                catch (Exception)
                {
                    // One entry the shell cannot describe does not stop the others.
                }
                finally
                {
                    entry->Release();
                }
            }
        }
        finally
        {
            if (entries != null)
            {
                entries->Release();
            }
            if (folder != null)
            {
                folder->Release();
            }
        }
        return found;
    }

    private static ShellApp? ReadEntry(IShellItem* entry)
    {
        var name = DisplayName(entry, SIGDN.SIGDN_NORMALDISPLAY);
        // The entry's name inside the folder is its AppUserModelID, and what
        // shell:AppsFolder\<it> opens, so it is the app's locator.
        var aumid = DisplayName(entry, SIGDN.SIGDN_PARENTRELATIVEPARSING);
        if (name is null || aumid is null)
        {
            return null;
        }
        string? target = null;
        string? arguments = null;
        if (entry->QueryInterface<IShellItem2>(out var properties).Succeeded)
        {
            try
            {
                target = StringProperty(properties, PInvoke.PKEY_Link_TargetParsingPath);
                arguments = StringProperty(properties, PInvoke.PKEY_Link_Arguments);
            }
            finally
            {
                properties->Release();
            }
        }
        return new ShellApp(name, aumid, target, arguments);
    }

    private static string? DisplayName(IShellItem* item, SIGDN form)
    {
        item->GetDisplayName(form, out var name);
        try
        {
            return name.ToString();
        }
        finally
        {
            PInvoke.CoTaskMemFree(name.Value);
        }
    }

    /// <summary>A text property of <paramref name="item"/>; null when it has none.</summary>
    private static string? StringProperty(IShellItem2* item, in PROPERTYKEY key)
    {
        PROPVARIANT value = default;
        try
        {
            item->GetProperty(key, out value);
            return value.vt == VARENUM.VT_LPWSTR && value.pwszVal.Value != null ? value.pwszVal.ToString() : null;
        }
        catch (Exception)
        {
            return null;
        }
        finally
        {
            PInvoke.PropVariantClear(ref value);
        }
    }
}
