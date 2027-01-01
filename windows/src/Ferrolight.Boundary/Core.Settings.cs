using System.Text;
using Ferrolight.Boundary.Interop;

namespace Ferrolight.Boundary;

/// <summary>Something in the settings file that could not be used: the setting's key (or a table's name, or empty for the whole file), what is wrong, and its line (0 when not known).</summary>
public sealed record SettingsProblem(string Key, string Message, int Line);

/// <summary>
/// A Quicklink of the settings (ADR 0019): the name shown and searched for, the
/// one word that finds it at once (empty for none), what it opens, with
/// <c>{query}</c> where the words typed for it go, and the keys that open it from
/// any app (empty for none).
/// </summary>
public sealed record Quicklink(string Name, string Keyword, string Address, string Hotkey = "");

/// <summary>
/// An app, file, folder, settings page or Command with a Keyword, a hotkey or both
/// in the settings (ADR 0020), each empty for none: its Kind and locator, as its
/// Results have them, and what to call it, even when it is <see cref="Gone"/>: not
/// found any more, which only the core says.
/// </summary>
public sealed record ItemKeys(Kind Kind, string Name, string Locator, string Keyword, string Hotkey, bool Gone = false);

/// <summary>What GitHub's answer to "Check for updates" means: a FERROLIGHT_RELEASE_ code.</summary>
public enum ReleaseOutcomeKind : uint
{
    UpToDate = Native.FERROLIGHT_RELEASE_UP_TO_DATE,
    Newer = Native.FERROLIGHT_RELEASE_NEWER,
    NoReleaseYet = Native.FERROLIGHT_RELEASE_NO_RELEASE_YET,
    Unreachable = Native.FERROLIGHT_RELEASE_UNREACHABLE,
    RateLimited = Native.FERROLIGHT_RELEASE_RATE_LIMITED,
    Refused = Native.FERROLIGHT_RELEASE_REFUSED,
    Unreadable = Native.FERROLIGHT_RELEASE_UNREADABLE,
}

/// <summary>
/// What the core made of GitHub's answer: what it means, the newest version and
/// its release page (empty unless there is one), and, when the check could not be
/// made, why, in a sentence a person can act on.
/// </summary>
public sealed record ReleaseOutcome(ReleaseOutcomeKind Kind, string Version, string Page, string Reason);

/// <summary>
/// What the settings window and first-run setup read and change through the core
/// (ADR 0005), and "Check for updates" (ADR 0006): the core decides, the app shows
/// what it decided.
/// </summary>
public sealed unsafe partial class Core
{
    /// <summary>A call on the settings as they are now.</summary>
    private delegate T SettingsCall<T>(FerrolightSettings* settings);

    /// <summary>Runs <paramref name="call"/> on the settings as they are now, or gives <paramref name="none"/> without a data folder.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    private T WithSettings<T>(T none, SettingsCall<T> call)
    {
        using var core = Hold();
        var settings = Native.ferrolight_core_settings(core.Pointer);
        if (settings == null)
        {
            return none;
        }
        try
        {
            return call(settings);
        }
        finally
        {
            Native.ferrolight_settings_free(settings);
        }
    }

    /// <summary>
    /// The list setting <paramref name="key"/>, such as "files.indexed_folders", as
    /// written in the file ("~", "~\Documents", "D:\Work"); empty if it is no list
    /// setting; null without a data folder.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IReadOnlyList<string>? SettingList(string key)
    {
        var keyBytes = Encoding.UTF8.GetBytes(key);
        return WithSettings<IReadOnlyList<string>?>(null, settings =>
        {
            fixed (byte* keyStart = keyBytes)
            {
                var count = Native.ferrolight_settings_list_count(settings, keyStart, (nuint)keyBytes.Length);
                var items = new string[(int)count];
                for (nuint i = 0; i < count; i++)
                {
                    nuint length;
                    var item = Native.ferrolight_settings_list_item(settings, keyStart, (nuint)keyBytes.Length, i, &length);
                    items[(int)i] = Utf8.Read(item, length);
                }
                return items;
            }
        });
    }

    /// <summary>Changes the list setting <paramref name="key"/> to <paramref name="items"/> and saves it. Writes a small file.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome SetSetting(string key, IReadOnlyList<string> items)
    {
        var keyBytes = Encoding.UTF8.GetBytes(key);
        return WithList(items.Select(Encoding.UTF8.GetBytes).ToArray(), (core, start, count) =>
        {
            fixed (byte* keyStart = keyBytes)
            {
                return (SetSettingOutcome)Native.ferrolight_core_set_setting_list(core, keyStart, (nuint)keyBytes.Length, start, count);
            }
        });
    }

    private delegate T ListCall<T>(FerrolightCore* core, FerrolightText* items, nuint count);

    /// <summary>Calls <paramref name="call"/> with <paramref name="items"/> as the core's list of texts, each pinned for the call.</summary>
    private T WithList<T>(byte[][] items, ListCall<T> call)
    {
        var handles = items.Select(bytes => System.Runtime.InteropServices.GCHandle.Alloc(bytes, System.Runtime.InteropServices.GCHandleType.Pinned)).ToArray();
        try
        {
            var texts = new FerrolightText[items.Length];
            for (var i = 0; i < items.Length; i++)
            {
                texts[i] = new FerrolightText { text = (byte*)handles[i].AddrOfPinnedObject(), len = (nuint)items[i].Length };
            }
            using var core = Hold();
            fixed (FerrolightText* start = texts)
            {
                // A list of none is still a list: the core takes null only with a count of 0, and a pinned empty array may be null.
                return call(core.Pointer, start, (nuint)texts.Length);
            }
        }
        finally
        {
            foreach (var handle in handles)
            {
                handle.Free();
            }
        }
    }

    /// <summary>
    /// The Quicklinks, in the order of the file: those it lists, or the ones that
    /// come with Ferrolight while it lists none. None without a data folder.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IReadOnlyList<Quicklink> Quicklinks() =>
        WithSettings<IReadOnlyList<Quicklink>>([], settings =>
        {
            var links = new List<Quicklink>();
            var count = Native.ferrolight_settings_quicklink_count(settings);
            for (nuint i = 0; i < count; i++)
            {
                FerrolightQuicklink link;
                if (Native.ferrolight_settings_quicklink(settings, i, &link))
                {
                    links.Add(new Quicklink(Utf8.Read(link.name, link.name_len), Utf8.Read(link.keyword, link.keyword_len), Utf8.Read(link.address, link.address_len), Utf8.Read(link.hotkey, link.hotkey_len)));
                }
            }
            return links;
        });

    /// <summary>
    /// Changes the one of <see cref="Quicklinks"/> that opens <paramref name="address"/>
    /// to <paramref name="link"/>, or removes it for null; with no address, adds
    /// <paramref name="link"/>. Saves the list. When it is refused,
    /// <see cref="SettingsRefusal"/> says why. Writes a small file.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome ChangeQuicklink(string? address, Quicklink? link)
    {
        var was = Encoding.UTF8.GetBytes(address ?? "");
        var name = Encoding.UTF8.GetBytes(link?.Name ?? "");
        var keyword = Encoding.UTF8.GetBytes(link?.Keyword ?? "");
        var opens = Encoding.UTF8.GetBytes(link?.Address ?? "");
        var hotkey = Encoding.UTF8.GetBytes(link?.Hotkey ?? "");
        using var core = Hold();
        fixed (byte* wasStart = was)
        fixed (byte* nameStart = name)
        fixed (byte* keywordStart = keyword)
        fixed (byte* opensStart = opens)
        fixed (byte* hotkeyStart = hotkey)
        {
            var given = new FerrolightQuicklink
            {
                name = nameStart,
                name_len = (nuint)name.Length,
                keyword = keywordStart,
                keyword_len = (nuint)keyword.Length,
                address = opensStart,
                address_len = (nuint)opens.Length,
                hotkey = hotkeyStart,
                hotkey_len = (nuint)hotkey.Length,
            };
            return (SetSettingOutcome)Native.ferrolight_core_change_quicklink(core.Pointer, wasStart, (nuint)was.Length, link is null ? null : &given);
        }
    }

    /// <summary>The Items other than Quicklinks and Snippets with a Keyword or a hotkey, in the order of the file. None without a data folder.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IReadOnlyList<ItemKeys> ItemsWithKeys() =>
        WithSettings<IReadOnlyList<ItemKeys>>([], settings =>
        {
            var items = new List<ItemKeys>();
            var count = Native.ferrolight_settings_item_count(settings);
            for (nuint i = 0; i < count; i++)
            {
                FerrolightItemKeys item;
                if (Native.ferrolight_settings_item(settings, i, &item))
                {
                    items.Add(new ItemKeys(
                        (Kind)item.kind,
                        Utf8.Read(item.name, item.name_len),
                        Utf8.Read(item.locator, item.locator_len),
                        Utf8.Read(item.keyword, item.keyword_len),
                        Utf8.Read(item.hotkey, item.hotkey_len),
                        item.gone));
                }
            }
            return items;
        });

    /// <summary>
    /// Gives the Item of the Kind and at the locator of <paramref name="item"/> its
    /// Keyword and hotkey, in place of any it has; with neither, it is taken off the
    /// list. When it is refused, <see cref="SettingsRefusal"/> says why, naming what
    /// has the Keyword or the hotkey already. Writes a small file.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome ChangeItem(ItemKeys item)
    {
        var name = Encoding.UTF8.GetBytes(item.Name);
        var locator = Encoding.UTF8.GetBytes(item.Locator);
        var keyword = Encoding.UTF8.GetBytes(item.Keyword);
        var hotkey = Encoding.UTF8.GetBytes(item.Hotkey);
        using var core = Hold();
        fixed (byte* nameStart = name)
        fixed (byte* locatorStart = locator)
        fixed (byte* keywordStart = keyword)
        fixed (byte* hotkeyStart = hotkey)
        {
            var given = new FerrolightItemKeys
            {
                name = nameStart,
                name_len = (nuint)name.Length,
                locator = locatorStart,
                locator_len = (nuint)locator.Length,
                keyword = keywordStart,
                keyword_len = (nuint)keyword.Length,
                hotkey = hotkeyStart,
                hotkey_len = (nuint)hotkey.Length,
                kind = (uint)item.Kind,
            };
            return (SetSettingOutcome)Native.ferrolight_core_change_item(core.Pointer, &given);
        }
    }

    /// <summary>What in the settings file could not be used when it was last read, in the order of its lines; none without a data folder.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IReadOnlyList<SettingsProblem> SettingsProblems() =>
        WithSettings<IReadOnlyList<SettingsProblem>>(Array.Empty<SettingsProblem>(), settings =>
        {
            var count = Native.ferrolight_settings_problem_count(settings);
            var problems = new SettingsProblem[(int)count];
            for (nuint i = 0; i < count; i++)
            {
                FerrolightSettingsProblem problem;
                if (Native.ferrolight_settings_problem(settings, i, &problem))
                {
                    problems[(int)i] = new SettingsProblem(Utf8.Read(problem.key, problem.key_len), Utf8.Read(problem.message, problem.message_len), (int)problem.line);
                }
            }
            return problems.Where(problem => problem is not null).ToArray();
        });

    /// <summary>
    /// Whether the settings file is not TOML at all: every setting has its default,
    /// and none can be changed until it is fixed in a text editor or reset. False
    /// without a data folder.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SettingsDamaged => WithSettings(false, settings => Native.ferrolight_settings_damaged(settings));

    /// <summary>
    /// Why the last change asked for was refused, in words a person can act on,
    /// such as that a hotkey needs a modifier key; null once a change is saved, the
    /// settings are reloaded or reset, or without a data folder.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public string? SettingsRefusal => WithSettings<string?>(null, settings =>
    {
        nuint length;
        var text = Native.ferrolight_settings_refusal(settings, &length);
        return text == null ? null : Utf8.Read(text, length);
    });

    /// <summary>
    /// Replaces the settings file with every setting at its default, keeping the old
    /// one beside it as settings.toml.old, and applies it. False without a data
    /// folder, or if the file could not be written.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ResetSettings()
    {
        using var core = Hold();
        return Native.ferrolight_core_reset_settings(core.Pointer);
    }

    /// <summary>
    /// Whether first-run setup is still to be gone through on this PC: true until
    /// <see cref="FinishSetup"/> records it in the data folder, beside settings.toml
    /// and never in it. False without a data folder.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetupDue
    {
        get
        {
            using var core = Hold();
            return Native.ferrolight_core_setup_due(core.Pointer);
        }
    }

    /// <summary>Records that first-run setup was finished. False without a data folder, or if the record could not be written.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool FinishSetup()
    {
        using var core = Hold();
        return Native.ferrolight_core_finish_setup(core.Pointer);
    }

    /// <summary>The one address "Check for updates" asks: the latest release of Ferrolight's repository on GitHub.</summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version.</exception>
    public static string LatestReleaseUrl
    {
        get
        {
            CheckAbiVersion();
            nuint length;
            var text = Native.ferrolight_latest_release_url(&length);
            return Utf8.Read(text, length);
        }
    }

    /// <summary>
    /// What GitHub's answer means for the version <paramref name="current"/>: the
    /// HTTP <paramref name="status"/> and <paramref name="body"/> of whatever
    /// answered, even an error, or a status of 0 when nothing answered. Reads only
    /// what it is given; it never touches the network.
    /// </summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version, or could not read it.</exception>
    public static ReleaseOutcome ReadLatestRelease(int status, ReadOnlySpan<byte> body, string current)
    {
        CheckAbiVersion();
        var currentBytes = Encoding.UTF8.GetBytes(current);
        FerrolightReleaseCheck* check;
        fixed (byte* bodyStart = body)
        fixed (byte* currentStart = currentBytes)
        {
            check = Native.ferrolight_read_latest_release((uint)Math.Max(0, status), bodyStart, (nuint)body.Length, currentStart, (nuint)currentBytes.Length);
        }
        if (check == null)
        {
            throw new InvalidOperationException("The core could not read GitHub's answer.");
        }
        try
        {
            FerrolightReleaseOutcome outcome;
            if (!Native.ferrolight_release_check_outcome(check, &outcome))
            {
                throw new InvalidOperationException("The core gave no outcome for GitHub's answer.");
            }
            return new ReleaseOutcome((ReleaseOutcomeKind)outcome.outcome, Utf8.Read(outcome.version, outcome.version_len),
                Utf8.Read(outcome.page, outcome.page_len), Utf8.Read(outcome.reason, outcome.reason_len));
        }
        finally
        {
            Native.ferrolight_release_check_free(check);
        }
    }
}
