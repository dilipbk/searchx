using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Com;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Open with…: the apps Windows recommends for a file's type, as Explorer's
/// "Open with" lists them, and opening the file with one. They are listed by the
/// file's extension, without opening the file, so a cloud file is not fetched to
/// list them; a folder has none. Called on a thread with COM, as the panel's is.
/// </summary>
public static unsafe class OpenWith
{
    /// <summary>The apps Windows recommends for <paramref name="path"/>'s type, the one it opens with by default marked; none for a folder or a file with no extension.</summary>
    public static IReadOnlyList<OpenWithApp> Apps(string path)
    {
        if (Directory.Exists(path) || Path.GetExtension(path) is not { Length: > 1 } extension)
        {
            return [];
        }
        var byDefault = Opener.Associated(extension, ASSOCSTR.ASSOCSTR_EXECUTABLE, "open");
        var apps = new List<OpenWithApp>();
        try
        {
            Each(extension, handler =>
            {
                var name = Text(handler, ui: false);
                if (name.Length > 0)
                {
                    var shown = Text(handler, ui: true);
                    apps.Add(new OpenWithApp(shown.Length > 0 ? shown : Path.GetFileNameWithoutExtension(name), name,
                        byDefault is not null && string.Equals(name, byDefault, StringComparison.OrdinalIgnoreCase)));
                }
                return false;
            });
        }
        catch (Exception exception)
        {
            Log.Error($"Windows did not list the apps that open {extension} files: {exception.Message}");
        }
        return apps;
    }

    /// <summary>
    /// Opens <paramref name="path"/> with <paramref name="app"/>, one <see cref="Apps"/>
    /// listed, as Explorer's "Open with" does. The app is started by Windows, so while
    /// Ferrolight still has the foreground it lets any process take it. False if the
    /// file or the app is no longer there.
    /// </summary>
    public static bool Open(string path, OpenWithApp app)
    {
        if (!Path.Exists(path) || Path.GetExtension(path) is not { Length: > 1 } extension)
        {
            return false;
        }
        IDataObject* data = null;
        try
        {
            if ((data = DataObject(path)) == null)
            {
                return false;
            }
            var opened = false;
            Each(extension, handler =>
            {
                if (!string.Equals(Text(handler, ui: false), app.Path, StringComparison.OrdinalIgnoreCase))
                {
                    return false;
                }
                PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
                handler.Value->Invoke(data);
                opened = true;
                return true;
            });
            return opened;
        }
        catch (Exception exception)
        {
            Log.Error($"{path} could not be opened with {app.Name}: {exception.Message}");
            return false;
        }
        finally
        {
            if (data != null)
            {
                data->Release();
            }
        }
    }

    /// <summary>Hands each handler Windows recommends for <paramref name="extension"/> to <paramref name="visit"/> until it returns true.</summary>
    private static void Each(string extension, Func<Pointer<IAssocHandler>, bool> visit)
    {
        IEnumAssocHandlers* handlers = null;
        PInvoke.SHAssocEnumHandlers(extension, ASSOC_FILTER.ASSOC_FILTER_RECOMMENDED, &handlers).ThrowOnFailure();
        try
        {
            while (true)
            {
                IAssocHandler* handler = null;
                uint fetched = 0;
                handlers->Next(1, &handler, &fetched);
                if (fetched == 0 || handler == null)
                {
                    return;
                }
                try
                {
                    if (visit(new Pointer<IAssocHandler>(handler)))
                    {
                        return;
                    }
                }
                finally
                {
                    handler->Release();
                }
            }
        }
        finally
        {
            handlers->Release();
        }
    }

    /// <summary>A handler's program path, or with <paramref name="ui"/> the name Windows shows for it; empty if it has none.</summary>
    private static string Text(Pointer<IAssocHandler> handler, bool ui)
    {
        PWSTR text = default;
        try
        {
            if (ui)
            {
                handler.Value->GetUIName(&text);
            }
            else
            {
                handler.Value->GetName(&text);
            }
            return text.Value == null ? "" : text.ToString();
        }
        catch (Exception)
        {
            return "";
        }
        finally
        {
            PInvoke.CoTaskMemFree(text.Value);
        }
    }

    /// <summary>The file at <paramref name="path"/> as the data object a handler opens; null if Windows cannot make one.</summary>
    private static IDataObject* DataObject(string path)
    {
        IShellItem* item = null;
        var itemId = IShellItem.IID_Guid;
        fixed (char* text = path)
        {
            if (PInvoke.SHCreateItemFromParsingName(text, null, &itemId, (void**)&item).Failed)
            {
                return null;
            }
        }
        try
        {
            IDataObject* data = null;
            var bind = PInvoke.BHID_DataObject;
            var dataId = IDataObject.IID_Guid;
            item->BindToHandler(null, &bind, &dataId, (void**)&data);
            return data;
        }
        catch (Exception)
        {
            return null;
        }
        finally
        {
            item->Release();
        }
    }

    /// <summary>A COM pointer carried through a lambda, which cannot take a pointer type.</summary>
    private readonly struct Pointer<T>(T* value) where T : unmanaged
    {
        public T* Value { get; } = value;
    }
}
