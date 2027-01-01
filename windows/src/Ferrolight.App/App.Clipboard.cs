using System.Collections.Concurrent;
using System.Diagnostics;
using System.Security.Cryptography;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>
/// The clipboard history on Windows (#55), as on the Mac: kept only once the
/// person turns it on, encrypted with a key DPAPI protects for them, recorded
/// from every copy except what password managers mark, and pasted into the app
/// that was in front. Windows senses and acts; the core keeps, refuses, lists,
/// pins and forgets (ADR 0004).
/// </summary>
public partial class App
{
    /// <summary>The notification after copying an entry that could not be pasted for the person.</summary>
    internal const string CopiedTitle = "Copied";
    internal const string PasteItYourself = "Press Ctrl+V to paste it.";
    internal const string PasteItYourselfIntoAdministrator =
        "Press Ctrl+V to paste it. Windows doesn't let Ferrolight type into apps run as administrator.";
    internal const string NotCopiedTitle = "Not copied";
    internal const string NotSavedTitle = "Not saved";
    private const string EntryGone = "It is no longer in the clipboard history.";

    private readonly BlockingCollection<CopySeen> _copies = new();
    private Thread? _recorder;
    private ClipboardOpening? _clipboardOpening;
    private bool _listeningToClipboard;

    /// <summary>A change to the clipboard, as seen on the interface's thread: when, and the program and app list in front then.</summary>
    private sealed record CopySeen(DateTimeOffset At, string? ProgramPath, IReadOnlyList<ShellApp> Apps);

    /// <summary>The last opening of the clipboard history, finished or not; done at once while it is off.</summary>
    internal Task ClipboardOpened { get; private set; } = Task.CompletedTask;

    /// <summary>Whether the clipboard history is open now, recording and listing.</summary>
    internal bool ClipboardIsOpen => _clipboardOpening?.State is ClipboardOpeningState.Opened or ClipboardOpeningState.StartedOver;

    /// <summary>A copy was handed to the core, and what it made of it. Raised on the recording thread; for the self-check.</summary>
    internal event Action<RecordClipboardOutcome>? ClipboardRecorded;

    /// <summary>The last notification about pasting, title and text; for the self-check and the screenshots' notes.</summary>
    internal (string Title, string Text)? LastPasteNotice { get; private set; }

    /// <summary>Whether the person keeps a clipboard history: off until they choose to, as the Mac asks first.</summary>
    internal bool KeepsClipboardHistory => _core!.SettingBool(SettingKeys.KeepClipboardHistory) == true;

    /// <summary>How the clipboard history stands, for the menu.</summary>
    internal ClipboardMenuState ClipboardMenu => new(
        KeepsClipboardHistory,
        _model!.ClipboardPaused,
        _core!.SettingNumber(SettingKeys.ClipboardKeepDays) ?? 30,
        _clipboardOpening is { State: ClipboardOpeningState.Unavailable, Problem: string problem } ? problem : null);

    /// <summary>
    /// Opens the clipboard history if the person keeps one and closes it if not,
    /// at launch and after any change to the settings, by the menu or by hand.
    /// Opening reads the history, so it runs on a thread of its own.
    /// </summary>
    private void ApplyClipboardSetting()
    {
        var keep = KeepsClipboardHistory;
        if (keep && _clipboardOpening is null)
        {
            OpenClipboardHistory();
        }
        else if (!keep && _clipboardOpening is not null)
        {
            StopListeningToClipboard();
            _core!.CloseClipboard();
            _clipboardOpening = null;
            ClipboardOpened = Task.CompletedTask;
            _model?.Refresh();
        }
    }

    private void OpenClipboardHistory()
    {
        var core = _core!;
        var folder = DataFolder;
        _clipboardOpening = new(ClipboardOpeningState.Unavailable, "It is being opened");
        ClipboardOpened = Task.Run(() => folder is null
                ? new ClipboardOpening(ClipboardOpeningState.Unavailable, ClipboardHistoryOpener.FolderFailed)
                : ClipboardHistoryOpener.Open(core, folder, new ClipboardKeyFile(Path.Combine(folder, ClipboardKeyFile.FileName)), NewKey))
            .ContinueWith(opened =>
            {
                var opening = opened.IsCompletedSuccessfully
                    ? opened.Result
                    : new ClipboardOpening(ClipboardOpeningState.Unavailable, ClipboardHistoryOpener.FolderFailed);
                var done = new TaskCompletionSource();
                _dispatcher!.TryEnqueue(() =>
                {
                    // Turned off again while it was opening: it stays closed.
                    if (_clipboardOpening is not null)
                    {
                        _clipboardOpening = opening;
                        Settle(opening);
                    }
                    else
                    {
                        core.CloseClipboard();
                    }
                    done.SetResult();
                });
                return done.Task;
            }, TaskScheduler.Default).Unwrap();
    }

    /// <summary>What opening the clipboard history came to, on the interface's thread: listens once it is open, and says why when it could not open.</summary>
    private void Settle(ClipboardOpening opening)
    {
        switch (opening.State)
        {
            case ClipboardOpeningState.StartedOver:
                Log.Error($"the clipboard history in {DataFolder} could not be read with its key, so it was started over.");
                ListenToClipboard();
                break;
            case ClipboardOpeningState.Opened:
                ListenToClipboard();
                break;
            default:
                Log.Error(ClipboardHistoryOpener.UnavailableLine(opening.Problem ?? ClipboardHistoryOpener.FolderFailed));
                break;
        }
        _model?.Refresh();
    }

    /// <summary>32 random bytes, the key of a new clipboard history.</summary>
    private static byte[] NewKey() => RandomNumberGenerator.GetBytes(CoreLibraryKeyLength);

    private const int CoreLibraryKeyLength = Boundary.Core.ClipboardKeyLength;

    private void ListenToClipboard()
    {
        if (_listeningToClipboard || _messages is null)
        {
            return;
        }
        if (_recorder is null)
        {
            _recorder = new Thread(RecordCopies) { IsBackground = true, Name = "Ferrolight clipboard" };
            _recorder.SetApartmentState(ApartmentState.MTA);
            _recorder.Start();
        }
        _listeningToClipboard = ClipboardContent.Listen(_messages.Handle);
        if (!_listeningToClipboard)
        {
            Log.Error("Windows did not agree to tell Ferrolight of changes to the clipboard, so nothing copied is recorded.");
        }
    }

    private void StopListeningToClipboard()
    {
        if (_listeningToClipboard && _messages is not null)
        {
            ClipboardContent.StopListening(_messages.Handle);
        }
        _listeningToClipboard = false;
    }

    /// <summary>
    /// The clipboard changed, on the interface's thread: notes when, and which
    /// program was in front, for the recording thread to read the copy.
    /// </summary>
    private void ClipboardChanged()
    {
        if (!ClipboardIsOpen)
        {
            return;
        }
        _copies.Add(new CopySeen(DateTimeOffset.UtcNow, ForegroundApp.ProgramPath(ForegroundApp.Window), AppList.Entries));
    }

    /// <summary>
    /// The recording thread: reads each copy off the clipboard, makes a bitmap a
    /// PNG, names the app it came from, and hands it to the core, which decides
    /// whether to keep it. A copy the panel lists is listed again once kept.
    /// </summary>
    private void RecordCopies()
    {
        uint lastSequence = 0;
        Dictionary<string, string?> descriptions = new(StringComparer.OrdinalIgnoreCase);
        foreach (var seen in _copies.GetConsumingEnumerable())
        {
            try
            {
                // Several changes may be told of for one copy; each is read once.
                var sequence = ClipboardContent.SequenceNumber;
                if (sequence == lastSequence)
                {
                    continue;
                }
                lastSequence = sequence;
                if (ClipboardContent.Read(owner: 0) is not { } snapshot)
                {
                    Log.Error("a copy could not be read: another app held the clipboard.");
                    continue;
                }
                if (ToCopied(snapshot, seen, descriptions) is not { } copied)
                {
                    continue;
                }
                var outcome = _core!.RecordClipboard(copied, out _);
                if (outcome is RecordClipboardOutcome.Failed)
                {
                    Log.Error("a copy could not be recorded in the clipboard history.");
                }
                ClipboardRecorded?.Invoke(outcome);
                if (outcome is RecordClipboardOutcome.Added or RecordClipboardOutcome.MovedToTop)
                {
                    _dispatcher?.TryEnqueue(() =>
                    {
                        if (_panel?.IsShown == true)
                        {
                            _model?.Refresh();
                        }
                    });
                }
            }
            catch (ObjectDisposedException)
            {
                return;
            }
            catch (Exception exception)
            {
                Log.Error($"a copy could not be recorded: {exception}");
            }
        }
    }

    /// <summary>What <paramref name="snapshot"/> is handed to the core as; null for nothing to record, as for Ferrolight's own paste.</summary>
    private static Copied? ToCopied(ClipboardSnapshot snapshot, CopySeen seen, Dictionary<string, string?> descriptions)
    {
        var copied = snapshot.Reading switch
        {
            CopyReading.Concealed => new Copied(ContentKind.None) { Concealed = true },
            CopyReading.Text => new Copied(ContentKind.Text) { Text = snapshot.Text },
            CopyReading.RichText => new Copied(ContentKind.RichText) { Text = snapshot.Text, Html = snapshot.Html, Rtf = snapshot.Rtf },
            CopyReading.Files => new Copied(ContentKind.Files) { Paths = snapshot.Paths },
            CopyReading.Png when snapshot.Png is byte[] png => Image(png, ClipboardImages.PngSize(png)),
            CopyReading.Dib when snapshot.Dib is byte[] dib && ImageCodec.DibToPng(dib) is { } kept =>
                Image(kept.Png, ((uint)kept.Width, (uint)kept.Height)),
            _ => null,
        };
        if (copied is null)
        {
            if (snapshot.Reading == CopyReading.Dib)
            {
                Log.Error("a copied bitmap could not be read.");
            }
            return null;
        }
        // Nothing of a concealed copy is kept, not even where it came from.
        if (copied.Concealed || seen.ProgramPath is not string path)
        {
            return copied with { CopiedAt = seen.At };
        }
        if (!descriptions.TryGetValue(path, out var description))
        {
            description = Description(path);
            descriptions[path] = description;
        }
        var listed = seen.Apps.FirstOrDefault(app => string.Equals(app.Target, path, StringComparison.OrdinalIgnoreCase))?.Name;
        return copied with { CopiedAt = seen.At, SourceAppId = path, SourceAppName = SourceAppName.For(path, listed, description) };
    }

    private static Copied Image(byte[] png, (uint Width, uint Height)? size) => new(ContentKind.Image)
    {
        Image = png,
        ImageFormat = ImageFormat.Png,
        ImageWidth = size?.Width ?? 0,
        ImageHeight = size?.Height ?? 0,
    };

    /// <summary>The description in a program's version information, such as "Notepad"; null if it has none.</summary>
    private static string? Description(string path)
    {
        try
        {
            return FileVersionInfo.GetVersionInfo(path).FileDescription;
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException or ArgumentException)
        {
            return null;
        }
    }

    /// <summary>
    /// A clipboard entry chosen, once the panel is hidden: puts it on the
    /// clipboard and pastes it.
    /// </summary>
    private void Paste(ClipboardEntry entry, bool keepFormatting)
    {
        if (_core!.ClipboardEntry(entry.Id) is not { } copied)
        {
            Log.Error("the clipboard entry chosen could not be pasted: it is gone, or could not be read.");
            Notify(NotCopiedTitle, EntryGone);
            return;
        }
        var content = ClipboardWriting.ForPaste(copied, keepFormatting);
        if (content.IsEmpty)
        {
            Log.Error($"the clipboard entry chosen holds nothing Windows apps take ({copied.Content}, {copied.ImageFormat}).");
            Notify(NotCopiedTitle, "Windows apps cannot take what it holds.");
            return;
        }
        var dib = content.Png is byte[] png && ImageCodec.Decode(png) is { } image
            ? ClipboardImages.DibFromBgra(image.Width, image.Height, image.Bgra)
            : null;
        Paste(content, dib, "a clipboard entry");
    }

    /// <summary>
    /// Puts <paramref name="content"/> on the clipboard, marked as Ferrolight's own,
    /// with <paramref name="dib"/>, an image's bitmap, and pastes it into the window
    /// that was in front before the panel, or as its hotkey was pressed. Where Windows
    /// would drop the keys, as into an app run as administrator, or that window is
    /// gone, it is only copied, and a notification says to paste it. False, saying so,
    /// if <paramref name="what"/> could not be put on the clipboard.
    /// </summary>
    private bool Paste(PasteContent content, byte[]? dib, string what)
    {
        var afterHotKey = _pressedOver is not null;
        var target = _pressedOver ?? _panel!.ShownOver;
        var outcome = ClipboardContent.Write(_messages!.Handle, content, dib);
        if (outcome != CopyOutcome.Copied)
        {
            var why = outcome == CopyOutcome.HeldByAnotherApp ? "Another app is holding the clipboard. Try again." : "Windows did not take it onto the clipboard.";
            Log.Error($"{what} could not be put on the clipboard ({outcome}).");
            Notify(NotCopiedTitle, why);
            return false;
        }
        if (!ForegroundApp.Exists(target))
        {
            Notify(CopiedTitle, PasteItYourself);
            return true;
        }
        if (!ForegroundApp.CanTypeInto(target))
        {
            Notify(CopiedTitle, PasteItYourselfIntoAdministrator);
            return true;
        }
        LastPasteNotice = null;
        ForegroundApp.BringToFront(target);
        _ = Task.Run(() =>
        {
            if (!Paster.PasteInto(target, TimeSpan.FromSeconds(1), afterHotKey))
            {
                _dispatcher?.TryEnqueue(() => Notify(CopiedTitle, PasteItYourself));
            }
        });
        return true;
    }

    private void Notify(string title, string text)
    {
        LastPasteNotice = (title, text);
        if (_tray?.Notify(title, text) != true)
        {
            Log.Error($"the notification \"{title}: {text}\" could not be shown.");
        }
    }

    /// <summary>"Show clipboard history": the panel, narrowed to the clipboard history.</summary>
    internal void ShowClipboardHistory()
    {
        _model!.ShowClipboardHistory();
        _panel!.ShowPanel();
    }

    /// <summary>
    /// "Keep clipboard history" chosen in the menu: saves the choice and opens or
    /// closes the history; turned off, what it holds stays, encrypted, for when it
    /// is turned on again. A message box says if the choice could not be saved.
    /// </summary>
    internal void SetKeepClipboardHistory(bool keep)
    {
        var outcome = _core!.SetSetting(SettingKeys.KeepClipboardHistory, keep);
        if (outcome != SetSettingOutcome.Saved)
        {
            Log.Error($"the clipboard history could not be turned {(keep ? "on" : "off")} ({outcome}).");
            ErrorBox.Show($"Ferrolight could not turn the clipboard history {(keep ? "on" : "off")}.\n\n{SettingNotSaved(outcome)}");
            return;
        }
        ApplyClipboardSetting();
    }

    /// <summary>"Keep entries for" chosen in the menu: saves how many days unpinned entries are kept, which the core applies at once.</summary>
    private void SetClipboardKeepDays(uint days)
    {
        var outcome = _core!.SetSetting(SettingKeys.ClipboardKeepDays, days);
        if (outcome != SetSettingOutcome.Saved)
        {
            Log.Error($"clipboard entries could not be kept for {days} days ({outcome}).");
            ErrorBox.Show($"Ferrolight could not keep clipboard entries for {days} days.\n\n{SettingNotSaved(outcome)}");
        }
        _model?.Refresh();
    }

    /// <summary>"Pause clipboard history" chosen in the menu; the history keeps the choice, and a message box says if it could not.</summary>
    internal void SetClipboardPaused(bool paused)
    {
        if (!_model!.SetClipboardPaused(paused))
        {
            Log.Error($"the clipboard history could not be {(paused ? "paused" : "resumed")}.");
            ErrorBox.Show($"Ferrolight could not {(paused ? "pause" : "resume")} the clipboard history.\n\n{WhereHistoryIsKept}");
        }
    }

    /// <summary>"Clear clipboard history" chosen in the menu: deletes every entry not pinned, as on the Mac; a message box says if it could not.</summary>
    private void ClearClipboardHistory()
    {
        if (!_model!.ClearClipboardHistory())
        {
            Log.Error("the clipboard history could not be cleared.");
            ErrorBox.Show($"Ferrolight could not clear the clipboard history.\n\n{WhereHistoryIsKept}");
        }
    }

    /// <summary>Why a setting was not saved, for a message box.</summary>
    private string SettingNotSaved(SetSettingOutcome outcome) => outcome switch
    {
        SetSettingOutcome.Damaged => $"The settings file, {_core!.SettingsPath}, could not be read, so it was not changed. Correct it in a text editor, then try again.",
        SetSettingOutcome.Failed => _core!.SettingsPath is string path
            ? $"The settings file, {path}, could not be saved."
            : "Windows did not say where Ferrolight may keep its settings.",
        _ => $"The setting was refused ({outcome}).",
    };

    /// <summary>The menu choices about the clipboard history; false for any other choice.</summary>
    private bool ChooseFromClipboardMenu(TrayChoice choice, ClipboardMenuState state)
    {
        if (TrayIcon.KeepDays(choice) is uint days)
        {
            SetClipboardKeepDays(days);
            return true;
        }
        switch (choice)
        {
            case TrayChoice.ShowClipboardHistory:
                ShowClipboardHistory();
                return true;
            case TrayChoice.KeepClipboardHistory:
                SetKeepClipboardHistory(!state.On);
                return true;
            case TrayChoice.PauseClipboardHistory:
                SetClipboardPaused(!state.Paused);
                return true;
            case TrayChoice.ClearClipboardHistory:
                ClearClipboardHistory();
                return true;
            default:
                return false;
        }
    }
}
