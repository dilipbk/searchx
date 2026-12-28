namespace Ferrolight.Shell;

/// <summary>A page of first-run setup, in the order they are shown (#57).</summary>
public enum SetupPage
{
    /// <summary>The icon, the wordmark and one sentence about Ferrolight; nothing is asked (ADR 0010).</summary>
    Welcome,
    /// <summary>The keys that show Ferrolight.</summary>
    Hotkey,
    /// <summary>What is indexed, in one line, with a way to change it.</summary>
    Files,
    /// <summary>Whether to keep a clipboard history, for how long, and the keys that show it, if any.</summary>
    Clipboard,
    /// <summary>Whether Ferrolight starts at login.</summary>
    StartAtLogin,
    /// <summary>How to try it; setup is finished on reaching it.</summary>
    Done,
}

/// <summary>What setup senses and does through Windows.</summary>
public sealed class SetupSenses
{
    /// <summary>Whether no other app holds the keys, written as settings.toml writes them.</summary>
    public Func<string, bool> IsFree { get; init; } = _ => true;

    /// <summary>Records through the core that setup was finished; false if it could not.</summary>
    public Func<bool> Finish { get; init; } = () => false;
}

/// <summary>
/// First-run setup, as the Mac's SetupModel: a welcome, then one question to a page, with Back and
/// Continue. Every answer is saved through the core as the settings window saves
/// it, and the core records when setup is finished and says whether it is due
/// (ADR 0004). Windows asks for no folder permission, so there is no page for it;
/// and when another app holds Alt+Space, setup says so and chooses the first free
/// keys of those ADR 0008 offers instead.
/// </summary>
public sealed class SetupModel
{
    private readonly string _home;
    private readonly SetupSenses _senses;
    /// <summary>The keys another app held when setup chose others instead; null once other keys are chosen by hand.</summary>
    private string? _replaced;
    private bool _choosingInstead;

    public SetupModel(SettingsModel settings, string home, SetupSenses senses)
    {
        Settings = settings;
        _home = home;
        _senses = senses;
        settings.Changed += () => Changed?.Invoke();
    }

    /// <summary>The settings, read from and changed through the core, with the hotkey's recording as the settings window has it.</summary>
    public SettingsModel Settings { get; }

    /// <summary>Anything setup shows changed.</summary>
    public event Action? Changed;

    public SetupPage Page { get; private set; } = SetupPage.Welcome;

    /// <summary>What became of registering the hotkey last; null until it is known.</summary>
    public HotKeyStatus? HotKeyStatus { get; private set; }

    /// <summary>Whether the core has recorded that setup was finished.</summary>
    public bool IsFinished { get; private set; }

    /// <summary>The pages, in order.</summary>
    public IReadOnlyList<SetupPage> Pages { get; } = Enum.GetValues<SetupPage>();

    /// <summary>The page's place among the pages, counting from 0.</summary>
    public int PageIndex => (int)Page;

    public bool CanGoBack => PageIndex > 0;

    /// <summary>
    /// Whether Continue may be clicked: not while a hotkey is being recorded, nor
    /// while the one that shows Ferrolight could not be registered, and not before the clipboard question is answered.
    /// </summary>
    public bool CanContinue => Page switch
    {
        SetupPage.Hotkey => !Settings.IsRecordingHotKey && HotKeyStatus is not { State: not HotKeyState.Registered },
        SetupPage.Clipboard => !Settings.IsRecordingHotKey && Settings.Settings.KeepClipboardHistory is not null,
        _ => true,
    };

    public void GoForward()
    {
        if (CanContinue && PageIndex + 1 < Pages.Count)
        {
            Show(Pages[PageIndex + 1]);
        }
    }

    public void GoBack()
    {
        if (CanGoBack)
        {
            Show(Pages[PageIndex - 1]);
        }
    }

    /// <summary>Goes straight to <paramref name="page"/>, as when setup is drawn for a picture.</summary>
    public void Open(SetupPage page) => Show(page);

    private void Show(SetupPage next)
    {
        // Only the page a hotkey is on says that the next keys become it.
        Settings.CancelRecordingHotKey();
        Page = next;
        if (next == SetupPage.Done && !IsFinished)
        {
            IsFinished = _senses.Finish();
        }
        Changed?.Invoke();
    }

    /// <summary>The hotkey saved, as settings.toml writes it.</summary>
    public string HotKey => Settings.Settings.Hotkey;

    /// <summary>Makes <paramref name="keys"/>, one of <see cref="HotKeyChoice.Offered"/>, the hotkey; the app registers it and says how that went through <see cref="HotKeyApplied"/>.</summary>
    public void ChooseHotKey(string keys)
    {
        Settings.CancelRecordingHotKey();
        _replaced = null;
        HotKeyStatus = null;
        Settings.SetHotKey(keys);
    }

    /// <summary>Starts taking the next keys pressed as the hotkey.</summary>
    public void StartRecordingHotKey()
    {
        _replaced = null;
        HotKeyStatus = null;
        Settings.StartRecordingHotKey();
    }

    /// <summary>
    /// What became of registering the hotkey, from the app. When another app holds
    /// the keys, the first free of the keys offered is chosen instead, once.
    /// </summary>
    public void HotKeyApplied(HotKeyStatus status)
    {
        HotKeyStatus = status;
        Settings.HotKeyApplied(status);
        if (status.State == HotKeyState.TakenByAnotherApp && !_choosingInstead
            && HotKeyChoice.FirstFreeInstead(status.Keys, _senses.IsFree) is string instead)
        {
            _choosingInstead = true;
            try
            {
                Settings.CancelRecordingHotKey();
                HotKeyStatus = null;
                Settings.SetHotKey(instead);
                _replaced = status.Keys;
            }
            finally
            {
                _choosingInstead = false;
            }
        }
        Changed?.Invoke();
    }

    /// <summary>Why the hotkey cannot be used, or which keys were chosen instead of taken ones, in sentences; null when there is nothing to say.</summary>
    public string? HotKeyProblem => HotKeyStatus switch
    {
        { State: HotKeyState.TakenByAnotherApp } status => $"{HotKeyChoice.TakenMessage(status.Keys)} Choose other keys.",
        { State: HotKeyState.Failed, Error: 0 } status => $"{status.Keys} cannot be used as the hotkey. Choose other keys.",
        { State: HotKeyState.Failed } status => $"{status.Keys} could not be set up (error {status.Error}). Choose other keys.",
        _ when _replaced is string taken => $"{HotKeyChoice.TakenMessage(taken)} {HotKey} is free, so it is chosen instead.",
        _ => null,
    };

    /// <summary>The indexed folders, as paths on this PC.</summary>
    public IReadOnlyList<string> IndexedFolders =>
        Settings.Settings.IndexedFolders.Select(folder => SettingsModel.FolderPath(folder, _home)).ToArray();

    /// <summary>The files page's one line saying what is indexed.</summary>
    public string FilesLine => Places() switch
    {
        [] => "No folder is indexed, so no file is found.",
        [var only] => $"Ferrolight finds the files and folders in {only} by their names.",
        var several => $"Ferrolight finds the files and folders in {string.Join(", ", several.Take(several.Count - 1))} and {several[^1]} by their names.",
    };

    /// <summary>The indexed folders, and the PC's built-in drives if the core indexes them: only with the user folder.</summary>
    private IReadOnlyList<string> Places() =>
        Settings.Settings is { BuiltInDrives: true } settings && settings.IndexedFolders.Contains("~")
            ? [.. IndexedFolders, "elsewhere on this PC's built-in drives"]
            : IndexedFolders;

    /// <summary>Indexes the folder at <paramref name="path"/>, chosen in Windows' folder picker, instead of those indexed; the core indexes it at once.</summary>
    public void ChooseFolder(string path) => Settings.SetFolders(SettingKeys.IndexedFolders, [path]);

    public void SetKeepClipboardHistory(bool keeps)
    {
        // The hotkey is offered only with a history to show.
        Settings.CancelRecordingHotKey();
        Settings.SetKeepClipboardHistory(keeps);
    }

    public void SetClipboardKeepDays(uint days) => Settings.SetClipboardKeepDays(days);

    public void SetStartAtLogin(bool starts) => Settings.SetStartAtLogin(starts);

    /// <summary>The last page's invitation, with the chosen hotkey.</summary>
    public string TryItText => $"Press {HotKey} to try it.";
}
