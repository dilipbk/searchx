using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>The settings the interface applies itself; the core applies the rest (ADR 0005).</summary>
[Flags]
public enum AppliedSettings
{
    None = 0,
    Hotkey = 1,
    Theme = 2,
    StartAtLogin = 4,
    ClipboardHistory = 8,
    ClipboardHotkey = 16,
    /// <summary>The hotkeys of the Quicklinks, the Snippets and the other Items (ADR 0020).</summary>
    ItemHotkeys = 32,
    WindowsHotkey = 64,
}

/// <summary>
/// Every setting as the core read it from settings.toml, with what it could not
/// use, whether the file is damaged, where it is, and why the last change asked
/// for was refused; read again after each change, as the Mac's AppSettings.
/// </summary>
public sealed record AppSettings(
    string Hotkey, string Theme, bool StartAtLogin, IReadOnlyList<string> IndexedFolders, bool BuiltInDrives, IReadOnlyList<string> ExcludedFolders,
    bool? KeepClipboardHistory, uint ClipboardKeepDays, string ClipboardHotkey, bool ShowWindowsInSearch, string WindowsHotkey, string SearchEngine, IReadOnlyList<Quicklink> Quicklinks, IReadOnlyList<Snippet> Snippets, IReadOnlyList<ItemKeys> Items, bool DownloadExchangeRates,
    IReadOnlyList<SettingsProblem> Problems, bool Damaged, string FilePath, string? Refusal)
{
    /// <summary>The settings <paramref name="core"/> keeps in its data folder; null without one.</summary>
    public static AppSettings? Read(Boundary.Core core) =>
        core.SettingsPath is not string path
            ? null
            : new AppSettings(
                core.SettingText(SettingKeys.Hotkey) ?? HotKeyStatus.DefaultKeys,
                core.SettingText(SettingKeys.Theme) ?? "system",
                core.SettingBool(SettingKeys.StartAtLogin) ?? false,
                core.SettingList(SettingKeys.IndexedFolders) ?? Array.Empty<string>(),
                core.SettingBool(SettingKeys.BuiltInDrives) ?? true,
                core.SettingList(SettingKeys.ExcludedFolders) ?? Array.Empty<string>(),
                core.SettingBool(SettingKeys.KeepClipboardHistory),
                core.SettingNumber(SettingKeys.ClipboardKeepDays) ?? 30,
                core.SettingText(SettingKeys.ClipboardHotkey) ?? "",
                core.SettingBool(SettingKeys.ShowWindowsInSearch) ?? true,
                core.SettingText(SettingKeys.WindowsHotkey) ?? "",
                core.SettingText(SettingKeys.SearchEngine) ?? "google",
                core.Quicklinks(),
                core.Snippets(),
                core.ItemsWithKeys(),
                core.SettingBool(SettingKeys.DownloadExchangeRates) ?? true,
                core.SettingsProblems(),
                core.SettingsDamaged,
                path,
                core.SettingsRefusal);

    /// <summary>The hotkeys of the Quicklinks, the Snippets and the other Items, no two the same, as the file writes them (ADR 0020).</summary>
    public IReadOnlyList<string> ItemHotkeys =>
        Quicklinks.Select(link => link.Hotkey).Concat(Snippets.Select(snippet => snippet.Hotkey)).Concat(Items.Select(item => item.Hotkey))
            .Where(keys => keys.Length > 0).ToArray();

    /// <summary>
    /// Which of the settings the interface applies changed from <paramref name="before"/>
    /// to <paramref name="after"/>; all of them when there was nothing before, as at launch.
    /// </summary>
    public static AppliedSettings Changes(AppSettings? before, AppSettings after)
    {
        if (before is null)
        {
            return AppliedSettings.Hotkey | AppliedSettings.Theme | AppliedSettings.StartAtLogin | AppliedSettings.ClipboardHistory
                | AppliedSettings.ClipboardHotkey | AppliedSettings.WindowsHotkey | AppliedSettings.ItemHotkeys;
        }
        var changes = AppliedSettings.None;
        if (before.Hotkey != after.Hotkey)
        {
            changes |= AppliedSettings.Hotkey;
        }
        if (before.Theme != after.Theme)
        {
            changes |= AppliedSettings.Theme;
        }
        if (before.StartAtLogin != after.StartAtLogin)
        {
            changes |= AppliedSettings.StartAtLogin;
        }
        if (before.KeepClipboardHistory != after.KeepClipboardHistory)
        {
            changes |= AppliedSettings.ClipboardHistory;
        }
        if (before.ClipboardHotkey != after.ClipboardHotkey)
        {
            changes |= AppliedSettings.ClipboardHotkey;
        }
        if (before.WindowsHotkey != after.WindowsHotkey)
        {
            changes |= AppliedSettings.WindowsHotkey;
        }
        if (!before.ItemHotkeys.SequenceEqual(after.ItemHotkeys))
        {
            changes |= AppliedSettings.ItemHotkeys;
        }
        return changes;
    }
}

/// <summary>A value for a setting, of the kind it takes.</summary>
public abstract record SettingValue
{
    public sealed record Bool(bool Value) : SettingValue;
    public sealed record Number(uint Value) : SettingValue;
    public sealed record Text(string Value) : SettingValue;
    public sealed record List(IReadOnlyList<string> Value) : SettingValue;
}

/// <summary>Where the settings are read from and changed: the core, or for pictures, settings held elsewhere.</summary>
public sealed class SettingsStore(
    Func<AppSettings?> read, Func<string, SettingValue, SetSettingOutcome> write, Func<string?, Quicklink?, SetSettingOutcome> changeQuicklink,
    Func<string?, Snippet?, SetSettingOutcome> changeSnippet, Func<ItemKeys, SetSettingOutcome> changeItem, Func<bool> reset)
{
    public AppSettings? Read() => read();

    public SetSettingOutcome Write(string key, SettingValue value) => write(key, value);

    /// <summary>Changes the Quicklink at <paramref name="address"/>, or adds one for null; removes it when <paramref name="link"/> is null.</summary>
    public SetSettingOutcome ChangeQuicklink(string? address, Quicklink? link) => changeQuicklink(address, link);

    /// <summary>Changes the Snippet called <paramref name="name"/>, or adds one for null; removes it when <paramref name="snippet"/> is null.</summary>
    public SetSettingOutcome ChangeSnippet(string? name, Snippet? snippet) => changeSnippet(name, snippet);

    /// <summary>Gives an Item its Keyword and hotkey; takes it off the list with neither.</summary>
    public SetSettingOutcome ChangeItem(ItemKeys item) => changeItem(item);

    public bool Reset() => reset();

    /// <summary>The settings <paramref name="core"/> keeps in its data folder.</summary>
    public static SettingsStore Over(Boundary.Core core) => new(
        () => AppSettings.Read(core),
        (key, value) => value switch
        {
            SettingValue.Bool flag => core.SetSetting(key, flag.Value),
            SettingValue.Number number => core.SetSetting(key, number.Value),
            SettingValue.Text text => core.SetSetting(key, text.Value),
            SettingValue.List list => core.SetSetting(key, list.Value),
            _ => SetSettingOutcome.WrongType,
        },
        core.ChangeQuicklink,
        core.ChangeSnippet,
        core.ChangeItem,
        core.ResetSettings);
}

/// <summary>Why a change was not made, shown under the setting it was for; an empty key for the whole file.</summary>
public sealed record SettingsNotice(string Key, string Text);

/// <summary>
/// The Quicklink being added or changed: the address the settings have it at, null
/// for one being added, and what its fields start with, or what the core refused.
/// </summary>
public sealed record QuicklinkEdit(string? SavedAddress, Quicklink Link);

/// <summary>
/// The Snippet being added or changed: the name the settings have it by, null for one
/// being added, what its fields start with, or what the core refused, and whether its
/// Keyword has the keyboard first.
/// </summary>
public sealed record SnippetEdit(string? SavedName, Snippet Snippet, bool AtKeyword = false);

/// <summary>A Snippet just removed, which can be put back, where it was in the list.</summary>
public sealed record RemovedSnippet(Snippet Snippet, int At);

/// <summary>
/// What the settings window shows and changes, as the Mac's SettingsModel: the
/// settings as the core read them, changed only through the core, which decides
/// what can be used and says why it refused anything (ADR 0004, ADR 0005).
/// </summary>
public sealed class SettingsModel
{
    private readonly SettingsStore _store;
    private readonly string _home;

    /// <summary>A model over <paramref name="store"/>'s settings, <paramref name="settings"/> until they are read again; folders in <paramref name="home"/> are written from <c>~</c>.</summary>
    public SettingsModel(AppSettings settings, SettingsStore store, string home)
    {
        Settings = settings;
        _store = store;
        _home = home;
    }

    /// <summary>A model over the settings <paramref name="core"/> keeps; null without a data folder.</summary>
    public static SettingsModel? Over(Boundary.Core core, string home)
    {
        var store = SettingsStore.Over(core);
        return store.Read() is AppSettings settings ? new SettingsModel(settings, store, home) : null;
    }

    /// <summary>The settings as last read.</summary>
    public AppSettings Settings { get; private set; }

    /// <summary>Why the last change was not made; null once one is.</summary>
    public SettingsNotice? Notice { get; private set; }

    /// <summary>The dotted key of the hotkey that the next keys pressed in the window become; null while none is recorded.</summary>
    public string? RecordingHotKey { get; private set; }

    /// <summary>Whether the next keys pressed in the window become a hotkey.</summary>
    public bool IsRecordingHotKey => RecordingHotKey is not null;

    /// <summary>Why the hotkey saved does not work, as another app holds it; null while it is registered.</summary>
    public string? HotKeyProblem { get; private set; }

    /// <summary>Why the clipboard history's hotkey does not work; null while it is registered, and while there is none.</summary>
    public string? ClipboardHotKeyProblem { get; private set; }

    /// <summary>Why the open windows' hotkey does not work; null while it is registered, and while there is none.</summary>
    public string? WindowsHotKeyProblem { get; private set; }

    /// <summary>The Quicklink being added or changed; null while none is.</summary>
    public QuicklinkEdit? QuicklinkEdit { get; private set; }

    /// <summary>The Item being given a Keyword or a hotkey, with what its form starts with, or what the core refused; null while none is.</summary>
    public ItemKeys? ItemEdit { get; private set; }

    /// <summary>The Snippet being added or changed; null while none is.</summary>
    public SnippetEdit? SnippetEdit { get; private set; }

    /// <summary>Whether a Quicklink, a Snippet or an Item is being added or changed: one at a time.</summary>
    public bool HasForm => QuicklinkEdit is not null || SnippetEdit is not null || ItemEdit is not null;

    /// <summary>The Snippet removed last, with the list as that left it; null once it is put back.</summary>
    private (RemovedSnippet Removed, IReadOnlyList<Snippet> Left)? _removed;

    /// <summary>The Snippet removed last, until the list changes again or the window closes; null for none.</summary>
    public RemovedSnippet? RemovedSnippet => _removed is { } last && last.Left.SequenceEqual(Settings.Snippets) ? last.Removed : null;

    /// <summary>The hotkey on the form of the Quicklink, the Snippet or the Item being changed, which saving it saves; empty for none.</summary>
    public string FormHotKey { get; private set; } = "";

    /// <summary>What the keys given type in any app until they are a hotkey, on the keyboard in use; null for keys that type nothing. The app says.</summary>
    public Func<string, string?> TypedBy { get; set; } = _ => null;

    /// <summary>What a person is told of the hotkey on the form when its keys type a character; null for any other.</summary>
    public string? FormHotKeyWarning =>
        FormHotKey.Length > 0 && TypedBy(FormHotKey) is { } typed ? HotKeyChoice.TypesMessage(FormHotKey, typed) : null;

    private IReadOnlyDictionary<string, HotKeyStatus> _itemHotKeys = new Dictionary<string, HotKeyStatus>();

    /// <summary>Anything the window shows changed.</summary>
    public event Action? Changed;

    /// <summary>Runs after each change is saved, for the app to apply it.</summary>
    public Action OnChange { get; set; } = () => { };

    /// <summary>Runs as recording a hotkey starts and stops, so the app can stop the hotkeys in use from taking the keys pressed meanwhile.</summary>
    public Action<bool> OnRecordingHotKey { get; set; } = _ => { };

    /// <summary>Reads the settings again, as after the file was edited elsewhere; the Quicklink or the Snippet being changed is left if it is no longer there.</summary>
    public void Refresh()
    {
        if (_store.Read() is AppSettings read)
        {
            Settings = read;
        }
        if (QuicklinkEdit?.SavedAddress is string address && QuicklinkAt(address) is null
            || SnippetEdit?.SavedName is string name && SnippetCalled(name) is null)
        {
            CloseForm();
        }
        Changed?.Invoke();
    }

    /// <summary>Makes the keys <paramref name="text"/> names, as settings.toml writes them, such as "Win+Alt+Space", the hotkey.</summary>
    public void SetHotKey(string text) => Set(SettingKeys.Hotkey, new SettingValue.Text(text));

    /// <summary>Makes the keys <paramref name="text"/> names the ones that show the clipboard history; none when it is empty.</summary>
    public void SetClipboardHotKey(string text) => Set(SettingKeys.ClipboardHotkey, new SettingValue.Text(text));

    /// <summary>Makes the keys <paramref name="text"/> names the ones that list the open windows; none when it is empty.</summary>
    public void SetWindowsHotKey(string text) => Set(SettingKeys.WindowsHotkey, new SettingValue.Text(text));

    /// <summary>Whether an ordinary Query finds open windows.</summary>
    public void SetShowWindowsInSearch(bool shows) => Set(SettingKeys.ShowWindowsInSearch, new SettingValue.Bool(shows));

    /// <summary>"system", "light" or "dark".</summary>
    public void SetTheme(string theme) => Set(SettingKeys.Theme, new SettingValue.Text(theme));

    public void SetStartAtLogin(bool starts) => Set(SettingKeys.StartAtLogin, new SettingValue.Bool(starts));

    public void SetKeepClipboardHistory(bool keeps) => Set(SettingKeys.KeepClipboardHistory, new SettingValue.Bool(keeps));

    public void SetClipboardKeepDays(uint days) => Set(SettingKeys.ClipboardKeepDays, new SettingValue.Number(days));

    /// <summary>Chooses the search engine by its key, such as "duckduckgo".</summary>
    public void SetSearchEngine(string engine) => Set(SettingKeys.SearchEngine, new SettingValue.Text(engine));

    public void SetDownloadExchangeRates(bool downloads) => Set(SettingKeys.DownloadExchangeRates, new SettingValue.Bool(downloads));

    public void SetBuiltInDrives(bool indexes) => Set(SettingKeys.BuiltInDrives, new SettingValue.Bool(indexes));

    /// <summary>Makes the list setting <paramref name="key"/> the folders at <paramref name="paths"/>, each written from <c>~</c> when it is in the user folder.</summary>
    public void SetFolders(string key, IEnumerable<string> paths) =>
        Set(key, new SettingValue.List(paths.Select(path => FolderText(path, _home)).ToArray()));

    /// <summary>Adds the folder at <paramref name="path"/> to the list setting <paramref name="key"/>, written from <c>~</c> when it is in the user folder, so the file works on another PC.</summary>
    public void AddFolder(string path, string key) =>
        Set(key, new SettingValue.List(Folders(key).Append(FolderText(path, _home)).ToArray()));

    /// <summary>Removes the folder at <paramref name="index"/> from the list setting <paramref name="key"/>.</summary>
    public void RemoveFolder(int index, string key)
    {
        var list = Folders(key).ToList();
        if (index < 0 || index >= list.Count)
        {
            return;
        }
        list.RemoveAt(index);
        Set(key, new SettingValue.List(list));
    }

    /// <summary>Starts adding a Quicklink, which <see cref="SaveQuicklink"/> saves.</summary>
    public void AddQuicklink() => StartQuicklink(new QuicklinkEdit(null, new Quicklink("", "", "")));

    /// <summary>Starts changing the Quicklink at <paramref name="address"/>, which <see cref="SaveQuicklink"/> saves; nothing while there is none, or the file cannot be changed.</summary>
    public void EditQuicklink(string address)
    {
        if (!Settings.Damaged && QuicklinkAt(address) is { } link)
        {
            StartQuicklink(new QuicklinkEdit(address, link));
        }
    }

    private void StartQuicklink(QuicklinkEdit edit)
    {
        if (SnippetEdit is not null)
        {
            KeepForm();
            return;
        }
        CloseForm();
        (QuicklinkEdit, FormHotKey) = (edit, edit.Link.Hotkey);
        Changed?.Invoke();
    }

    /// <summary>Closes the form of the Quicklink, the Snippet or the Item being changed, if there is one, with why it was refused and the hotkey being recorded.</summary>
    private void CloseForm()
    {
        CancelRecordingHotKey();
        Notice = null;
        (QuicklinkEdit, SnippetEdit, ItemEdit, FormHotKey) = (null, null, null, "");
    }

    /// <summary>
    /// Says on the form being filled in that it is to be saved or cancelled first, as
    /// another asked for from the panel would lose what is typed, which can be long.
    /// </summary>
    private void KeepForm()
    {
        var key = SnippetEdit is not null ? SettingKeys.Snippets : QuicklinkEdit is not null ? SettingKeys.Quicklinks : SettingKeys.Items;
        Notice = new SettingsNotice(key, "save or cancel this one first");
        Changed?.Invoke();
    }

    /// <summary>Saves the Quicklink being added or changed as <paramref name="typed"/>, with the form's hotkey; one the core refuses is explained and stays as it was typed.</summary>
    public void SaveQuicklink(Quicklink typed)
    {
        if (QuicklinkEdit is not { } edit)
        {
            return;
        }
        CancelRecordingHotKey();
        typed = typed with { Hotkey = FormHotKey };
        var saved = IsSaved(SettingKeys.Quicklinks, _store.ChangeQuicklink(edit.SavedAddress, typed));
        if (saved)
        {
            CloseForm();
        }
        else
        {
            QuicklinkEdit = edit with { Link = typed };
        }
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Stops adding or changing a Quicklink, keeping the list as it is.</summary>
    public void CancelQuicklink()
    {
        if (QuicklinkEdit is null)
        {
            return;
        }
        CloseForm();
        Changed?.Invoke();
    }

    /// <summary>Removes the Quicklink at <paramref name="address"/>.</summary>
    public void RemoveQuicklink(string address)
    {
        var saved = IsSaved(SettingKeys.Quicklinks, _store.ChangeQuicklink(address, null));
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Starts adding a Snippet, with <paramref name="text"/> in it if it is made from a copied one, which <see cref="SaveSnippet"/> saves; nothing while the file cannot be changed.</summary>
    public void AddSnippet(string text = "")
    {
        if (!Settings.Damaged)
        {
            StartSnippet(new SnippetEdit(null, new Snippet("", text)));
        }
    }

    /// <summary>Starts changing the Snippet called <paramref name="name"/>, at its Keyword if <paramref name="atKeyword"/>, which <see cref="SaveSnippet"/> saves; nothing while there is none, or the file cannot be changed.</summary>
    public void EditSnippet(string name, bool atKeyword = false)
    {
        if (!Settings.Damaged && SnippetCalled(name) is { } snippet)
        {
            StartSnippet(new SnippetEdit(name, snippet, atKeyword));
        }
    }

    private void StartSnippet(SnippetEdit edit)
    {
        if (HasForm)
        {
            KeepForm();
            return;
        }
        CloseForm();
        (SnippetEdit, FormHotKey) = (edit, edit.Snippet.Hotkey);
        Changed?.Invoke();
    }

    private Snippet? SnippetCalled(string name) => Settings.Snippets.FirstOrDefault(snippet => snippet.Name == name);

    /// <summary>Saves the Snippet being added or changed as <paramref name="typed"/>, with the form's hotkey; one the core refuses is explained and stays as it was typed.</summary>
    public void SaveSnippet(Snippet typed)
    {
        if (SnippetEdit is not { } edit)
        {
            return;
        }
        CancelRecordingHotKey();
        typed = typed with { Hotkey = FormHotKey };
        var saved = ChangeSnippet(edit.SavedName, typed);
        if (saved)
        {
            CloseForm();
        }
        else
        {
            SnippetEdit = edit with { Snippet = typed };
        }
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Stops adding or changing a Snippet, keeping the list as it is.</summary>
    public void CancelSnippet()
    {
        if (SnippetEdit is null)
        {
            return;
        }
        CloseForm();
        Changed?.Invoke();
    }

    /// <summary>Removes the Snippet called <paramref name="name"/> at once; <see cref="UndoRemoveSnippet"/> puts it back.</summary>
    public void RemoveSnippet(string name)
    {
        var at = Settings.Snippets.ToList().FindIndex(snippet => snippet.Name == name);
        if (at < 0)
        {
            return;
        }
        var removed = new RemovedSnippet(Settings.Snippets[at], at);
        var saved = ChangeSnippet(name, null);
        if (saved)
        {
            _removed = (removed, Settings.Snippets);
        }
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Puts the Snippet removed last back as it was; refused, as when its Keyword was taken meanwhile, it can still be.</summary>
    public void UndoRemoveSnippet()
    {
        if (RemovedSnippet is not { } removed)
        {
            return;
        }
        var saved = ChangeSnippet(null, removed.Snippet);
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Ends the offer to put a Snippet back, as the window closes.</summary>
    public void ForgetRemovedSnippet() => _removed = null;

    /// <summary>Has the core change the list of Snippets, which ends the offer to put back the one removed before; true if it was saved.</summary>
    private bool ChangeSnippet(string? name, Snippet? snippet)
    {
        if (!IsSaved(SettingKeys.Snippets, _store.ChangeSnippet(name, snippet)))
        {
            return false;
        }
        _removed = null;
        return true;
    }

    /// <summary>
    /// Starts giving <paramref name="item"/> a Keyword or a hotkey, from those it has in
    /// the settings if any, which <see cref="SaveItem"/> saves; nothing while the file
    /// cannot be changed.
    /// </summary>
    public void EditItem(ItemKeys item)
    {
        if (Settings.Damaged)
        {
            return;
        }
        if (SnippetEdit is not null)
        {
            KeepForm();
            return;
        }
        CloseForm();
        ItemEdit = Settings.Items.FirstOrDefault(listed => IsSame(listed, item)) ?? item;
        FormHotKey = ItemEdit.Hotkey;
        Changed?.Invoke();
    }

    /// <summary>Whether two are about the same Item, whatever keys each has.</summary>
    public static bool IsSame(ItemKeys first, ItemKeys second) => first.Kind == second.Kind && first.Locator == second.Locator;

    /// <summary>Gives the Item being changed the Keyword typed and the form's hotkey; what the core refuses is explained and stays as it was typed.</summary>
    public void SaveItem(string keyword)
    {
        if (ItemEdit is not { } edit)
        {
            return;
        }
        CancelRecordingHotKey();
        edit = edit with { Keyword = keyword, Hotkey = FormHotKey };
        var saved = IsSaved(SettingKeys.Items, _store.ChangeItem(edit));
        if (saved)
        {
            CloseForm();
        }
        else
        {
            ItemEdit = edit;
        }
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Stops changing an Item, keeping what it has.</summary>
    public void CancelItem()
    {
        if (ItemEdit is null)
        {
            return;
        }
        CloseForm();
        Changed?.Invoke();
    }

    /// <summary>Takes the Keyword and the hotkey from <paramref name="item"/>.</summary>
    public void RemoveItem(ItemKeys item)
    {
        var saved = IsSaved(SettingKeys.Items, _store.ChangeItem(item with { Keyword = "", Hotkey = "" }));
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>The hotkey whose setting is <paramref name="key"/>, or the form's for the list the form is of; empty for none.</summary>
    public string HotKeyOf(string key) => key switch
    {
        SettingKeys.Hotkey => Settings.Hotkey,
        SettingKeys.ClipboardHotkey => Settings.ClipboardHotkey,
        SettingKeys.WindowsHotkey => Settings.WindowsHotkey,
        _ => FormHotKey,
    };

    /// <summary>Removes the hotkey whose setting is <paramref name="key"/>, or the form's; the one that shows Ferrolight cannot be.</summary>
    public void RemoveHotKey(string key)
    {
        if (key == SettingKeys.ClipboardHotkey)
        {
            SetClipboardHotKey("");
        }
        else if (key == SettingKeys.WindowsHotkey)
        {
            SetWindowsHotKey("");
        }
        else if (key != SettingKeys.Hotkey)
        {
            FormHotKey = "";
            Changed?.Invoke();
        }
    }

    private Quicklink? QuicklinkAt(string address) => Settings.Quicklinks.FirstOrDefault(link => link.Address == address);

    /// <summary>Starts taking the next keys pressed as the hotkey whose setting is <paramref name="key"/>.</summary>
    public void StartRecordingHotKey(string key = SettingKeys.Hotkey)
    {
        if (RecordingHotKey == key)
        {
            return;
        }
        Notice = null;
        var started = !IsRecordingHotKey;
        RecordingHotKey = key;
        if (started)
        {
            OnRecordingHotKey(true);
        }
        Changed?.Invoke();
    }

    /// <summary>Stops recording, keeping the hotkeys as they are; why keys pressed were refused goes with it.</summary>
    public void CancelRecordingHotKey()
    {
        if (!IsRecordingHotKey)
        {
            return;
        }
        if (Notice?.Key == RecordingHotKey)
        {
            Notice = null;
        }
        RecordingHotKey = null;
        OnRecordingHotKey(false);
        Changed?.Invoke();
    }

    /// <summary>
    /// Takes the key <paramref name="virtualKey"/> pressed with <paramref name="held"/>
    /// as the hotkey being recorded: Esc alone stops recording, a modifier alone
    /// waits for the key, and keys the core refuses are explained while recording
    /// goes on, except on a form, which saves them with the rest. False, doing nothing, while not recording, so the key goes where it would have.
    /// </summary>
    public bool RecordHotKey(int virtualKey, Modifiers held)
    {
        if (RecordingHotKey is not string key)
        {
            return false;
        }
        if (HotKeyKeys.Cancels(virtualKey, held))
        {
            Notice = null;
            CancelRecordingHotKey();
            return true;
        }
        var text = HotKeyKeys.FromPress(virtualKey, held);
        if (text is not null && key is (SettingKeys.Quicklinks or SettingKeys.Snippets or SettingKeys.Items))
        {
            FormHotKey = text;
            Notice = null;
            CancelRecordingHotKey();
            return true;
        }
        if (text is null || !Write(key, new SettingValue.Text(text)))
        {
            Changed?.Invoke();
            return true;
        }
        // Recording stops before the change is applied, so the new hotkey is the one registered.
        RecordingHotKey = null;
        OnRecordingHotKey(false);
        Changed?.Invoke();
        OnChange();
        return true;
    }

    /// <summary>What came of registering the hotkey, from the app: another app holding the keys is said under it.</summary>
    public void HotKeyApplied(HotKeyStatus status)
    {
        HotKeyProblem = Problem(status);
        Changed?.Invoke();
    }

    /// <summary>What came of registering the clipboard history's hotkey, from the app; null when there is none.</summary>
    public void ClipboardHotKeyApplied(HotKeyStatus? status)
    {
        ClipboardHotKeyProblem = status is HotKeyStatus applied ? Problem(applied) : null;
        Changed?.Invoke();
    }

    /// <summary>What came of registering the open windows' hotkey, from the app; null when there is none.</summary>
    public void WindowsHotKeyApplied(HotKeyStatus? status)
    {
        WindowsHotKeyProblem = status is HotKeyStatus applied ? Problem(applied) : null;
        Changed?.Invoke();
    }

    /// <summary>What came of registering each hotkey of a Quicklink, a Snippet or another Item, by its keys as the file writes them, from the app.</summary>
    public void ItemHotKeysApplied(IReadOnlyDictionary<string, HotKeyStatus> statuses)
    {
        _itemHotKeys = statuses;
        Changed?.Invoke();
    }

    /// <summary>Why the keys <paramref name="hotkey"/> of a Quicklink, a Snippet or another Item do not work; null while they do, and before they are registered.</summary>
    public string? ItemHotKeyProblem(string hotkey) => _itemHotKeys.TryGetValue(hotkey, out var status) ? Problem(status) : null;

    private static string? Problem(HotKeyStatus status) => status.State switch
    {
        HotKeyState.Registered => null,
        HotKeyState.TakenByAnotherApp => HotKeyChoice.TakenMessage(status.Keys),
        _ when status.Error == 0 => $"{status.Keys} cannot be used as the hotkey.",
        _ => $"{status.Keys} could not be set up (error {status.Error}).",
    };

    /// <summary>Replaces settings.toml with every setting's default, keeping the old one beside it as settings.toml.old.</summary>
    public void Reset()
    {
        if (!_store.Reset())
        {
            Notice = new SettingsNotice("", "The settings file could not be written.");
            Changed?.Invoke();
            return;
        }
        Notice = null;
        ForgetRemovedSnippet();
        Refresh();
        OnChange();
    }

    /// <summary><paramref name="path"/> as settings.toml writes a folder: <c>~</c> for the user folder and <c>~\</c> followed by the rest for one in it, otherwise in full; compared ignoring case, as Windows compares paths.</summary>
    public static string FolderText(string path, string home)
    {
        path = path.TrimEnd('\\', '/');
        home = home.TrimEnd('\\', '/');
        if (string.Equals(path, home, StringComparison.OrdinalIgnoreCase))
        {
            return "~";
        }
        return path.StartsWith(home + "\\", StringComparison.OrdinalIgnoreCase) ? "~\\" + path[(home.Length + 1)..] : path;
    }

    /// <summary>A folder as settings.toml writes it, as the settings window shows it: a path on this PC, since <c>~</c> means little on Windows.</summary>
    public string FolderShown(string folder) => FolderPath(folder, _home);

    /// <summary>A folder as settings.toml writes it, as a path on this PC: <c>~</c> is the user folder.</summary>
    public static string FolderPath(string folder, string home) =>
        folder == "~" ? home
        : folder.StartsWith("~\\", StringComparison.Ordinal) || folder.StartsWith("~/", StringComparison.Ordinal)
            ? home.TrimEnd('\\') + "\\" + folder[2..].Replace('/', '\\')
            : folder;

    /// <summary>A problem in the file, as the window lists it: "Line 2, general.theme: …".</summary>
    public static string Describe(SettingsProblem problem)
    {
        var where = problem.Key.Length > 0 ? problem.Key : "settings.toml";
        return problem.Line > 0 ? $"Line {problem.Line}, {where}: {problem.Message}" : $"{where}: {problem.Message}";
    }

    /// <summary><paramref name="text"/> as a sentence: a capital first letter and a full stop.</summary>
    public static string Sentence(string text)
    {
        if (text.Length == 0)
        {
            return text;
        }
        var sentence = char.ToUpperInvariant(text[0]) + text[1..];
        return sentence[^1] is '.' or '!' or '?' ? sentence : sentence + ".";
    }

    private IReadOnlyList<string> Folders(string key) =>
        key == SettingKeys.ExcludedFolders ? Settings.ExcludedFolders : Settings.IndexedFolders;

    private void Set(string key, SettingValue value)
    {
        var saved = Write(key, value);
        Changed?.Invoke();
        if (saved)
        {
            OnChange();
        }
    }

    /// <summary>Asks the store to change <paramref name="key"/>; true if it was saved.</summary>
    private bool Write(string key, SettingValue value) => IsSaved(key, _store.Write(key, value));

    /// <summary>Reads the settings back after the change asked for <paramref name="key"/> came to <paramref name="outcome"/>; true if it was saved, and otherwise the core's reason is the notice.</summary>
    private bool IsSaved(string key, SetSettingOutcome outcome)
    {
        if (_store.Read() is AppSettings read)
        {
            Settings = read;
        }
        if (outcome != SetSettingOutcome.Saved)
        {
            Notice = new SettingsNotice(key, Settings.Refusal ?? outcome switch
            {
                SetSettingOutcome.Damaged => "settings.toml is not valid TOML: fix it in a text editor, or reset it.",
                _ => $"The setting could not be changed ({outcome}).",
            });
            return false;
        }
        Notice = null;
        return true;
    }
}
