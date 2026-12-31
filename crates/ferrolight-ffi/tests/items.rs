//! The Keywords and hotkeys of Items through the boundary: what their rows say,
//! what pressing a hotkey does, and changing the list (ADR 0020).

mod support;

use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_change_item, ferrolight_core_change_quicklink, ferrolight_core_free,
    ferrolight_core_hotkey, ferrolight_core_new, ferrolight_core_record_pick,
    ferrolight_core_reload_settings, ferrolight_core_replace_items, ferrolight_core_search,
    ferrolight_core_set_data_directory, ferrolight_core_settings, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, ferrolight_settings_free,
    ferrolight_settings_item, ferrolight_settings_item_count, ferrolight_settings_quicklink,
    ferrolight_settings_quicklink_count, ferrolight_settings_refusal, FerrolightCore,
    FerrolightItem, FerrolightItemKeys, FerrolightQuicklink, FerrolightResult, FerrolightResults,
};

use crate::support::TempFolder;

const KIND_APP: u32 = 0;
const KIND_FILE: u32 = 1;
const KIND_ANSWER: u32 = 3;
const KIND_SETTINGS: u32 = 5;
const KIND_COMMAND: u32 = 7;
const KIND_SCOPE: u32 = 9;
const KIND_QUICKLINK: u32 = 10;
const SAVED: u32 = 0;
const INVALID: u32 = 3;
const FAILED: u32 = 5;

const GOOGLE: &str = "https://www.google.com/search?q={query}";
const NOTES: &str = "https://notes.example/";

/// `keys`, such as `Alt+Shift+P`, as this system writes them.
fn keys(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        keys.replace("Alt", "Option")
    } else {
        keys.to_string()
    }
}

fn text(pointer: *const u8, len: usize) -> String {
    if pointer.is_null() {
        assert_eq!(len, 0);
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // what it came from is freed, which it is not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("text from the boundary is UTF-8")
}

/// A Result read back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Shown {
    kind: u32,
    name: String,
    locator: String,
    keyword: String,
    note: String,
    fill: String,
    choosable: bool,
}

/// Every Result in `results`, which are freed.
fn read(results: *mut FerrolightResults) -> Vec<Shown> {
    assert!(!results.is_null());
    // SAFETY: `results` is live until it is freed, once, after the last read.
    unsafe {
        let shown = (0..ferrolight_results_count(results))
            .map(|index| {
                let mut row = FerrolightResult::default();
                assert!(ferrolight_results_get(results, index, &mut row));
                Shown {
                    kind: row.kind,
                    name: text(row.name, row.name_len),
                    locator: text(row.locator, row.locator_len),
                    keyword: text(row.keyword, row.keyword_len),
                    note: text(row.note, row.note_len),
                    fill: text(row.fill, row.fill_len),
                    choosable: row.choosable,
                }
            })
            .collect();
        ferrolight_results_free(results);
        shown
    }
}

/// A core with a data folder of its own.
struct Held {
    core: *mut FerrolightCore,
    folder: TempFolder,
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: freed once, and not used again.
        unsafe { ferrolight_core_free(self.core) };
    }
}

impl Held {
    /// A core with the settings file `settings`.
    fn new(settings: &str) -> Held {
        let folder = TempFolder::new("items");
        fs::write(folder.at("settings.toml"), settings).unwrap();
        let core = ferrolight_core_new();
        let path = folder.text();
        // SAFETY: `path` outlives the call.
        assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
        Held { core, folder }
    }

    /// Replaces the Items of `kind` with ones called `names`, each at `/` and
    /// its name.
    fn list(&self, kind: u32, names: &[&str]) {
        let locators: Vec<String> = names.iter().map(|name| format!("/{name}")).collect();
        let items: Vec<FerrolightItem> = names
            .iter()
            .zip(&locators)
            .map(|(name, locator)| FerrolightItem {
                name: name.as_ptr(),
                name_len: name.len(),
                locator: locator.as_ptr(),
                locator_len: locator.len(),
            })
            .collect();
        // SAFETY: `items` and the text it points at outlive the call.
        assert!(unsafe {
            ferrolight_core_replace_items(self.core, kind, items.as_ptr(), items.len())
        });
    }

    fn search(&self, query: &str) -> Vec<Shown> {
        // SAFETY: `query` outlives the call.
        read(unsafe { ferrolight_core_search(self.core, query.as_ptr(), query.len(), 50) })
    }

    fn press(&self, hotkey: &str) -> Vec<Shown> {
        // SAFETY: `hotkey` outlives the call.
        read(unsafe { ferrolight_core_hotkey(self.core, hotkey.as_ptr(), hotkey.len()) })
    }

    /// Gives the Item called `name` a Keyword and a hotkey.
    fn change(&self, kind: u32, name: &str, keyword: &str, hotkey: &str) -> u32 {
        let locator = format!("/{name}");
        let item = item(kind, name, &locator, keyword, hotkey);
        // SAFETY: `item` and the text it points at outlive the call.
        unsafe { ferrolight_core_change_item(self.core, &item) }
    }

    /// Each Item listed: its Kind, name, locator, Keyword, hotkey and whether it
    /// is gone; and why the last change was refused.
    #[allow(clippy::type_complexity)]
    fn listed(&self) -> (Vec<(u32, String, String, String, String, bool)>, String) {
        // SAFETY: the settings are alive until they are freed below, once.
        unsafe {
            let settings = ferrolight_core_settings(self.core);
            let count = ferrolight_settings_item_count(settings);
            let mut out = item(0, "", "", "", "");
            let items = (0..count)
                .map(|index| {
                    assert!(ferrolight_settings_item(settings, index, &mut out));
                    (
                        out.kind,
                        text(out.name, out.name_len),
                        text(out.locator, out.locator_len),
                        text(out.keyword, out.keyword_len),
                        text(out.hotkey, out.hotkey_len),
                        out.gone,
                    )
                })
                .collect();
            assert!(!ferrolight_settings_item(settings, count, &mut out));
            assert!(!ferrolight_settings_item(settings, 0, ptr::null_mut()));
            let mut len = 0;
            let refusal = ferrolight_settings_refusal(settings, &mut len);
            let refusal = text(refusal, len);
            ferrolight_settings_free(settings);
            (items, refusal)
        }
    }
}

fn item(kind: u32, name: &str, locator: &str, keyword: &str, hotkey: &str) -> FerrolightItemKeys {
    FerrolightItemKeys {
        name: name.as_ptr(),
        name_len: name.len(),
        locator: locator.as_ptr(),
        locator_len: locator.len(),
        keyword: keyword.as_ptr(),
        keyword_len: keyword.len(),
        hotkey: hotkey.as_ptr(),
        hotkey_len: hotkey.len(),
        kind,
        gone: false,
    }
}

/// An entry of the settings file for the Item called `name`.
fn entry(kind: &str, name: &str, more: &str) -> String {
    format!("[[items]]\nname = \"{name}\"\nkind = \"{kind}\"\nitem = \"/{name}\"\n{more}\n\n")
}

#[test]
fn a_row_says_its_items_keyword_and_a_whole_one_comes_first() {
    let held = Held::new(
        &(entry("app", "Photoshop", "keyword = \"ps\"")
            + &entry("app", "Files Pro", "keyword = \"file\"")
            + &entry("app", "Calculator", "keyword = \"usd\"")),
    );
    held.list(
        KIND_APP,
        &["PS Remote", "Photoshop", "Files Pro", "Calculator"],
    );

    let rows = held.search("ps");
    let first = Shown {
        kind: KIND_APP,
        name: "Photoshop".into(),
        locator: "/Photoshop".into(),
        keyword: "ps".into(),
        choosable: true,
        ..Shown::default()
    };
    assert_eq!(rows[0], first);
    assert_eq!((&*rows[1].name, &*rows[1].keyword), ("PS Remote", ""));
    assert_eq!(held.search("photosh")[0], first);

    // No Scope of the same name is offered above it, but an answer is.
    let rows = held.search("file");
    assert_eq!(rows[0].name, "Files Pro");
    assert!(rows.iter().all(|row| row.kind != KIND_SCOPE));
    // A Quicklink's is in its note already.
    let rows = held.search("g");
    let google = rows.iter().find(|row| row.kind == KIND_QUICKLINK).unwrap();
    assert_eq!((&*google.keyword, &*google.note), ("", "g · google.com"));
    let rows = held.search("usd");
    let answers = rows.iter().take_while(|row| row.kind == KIND_ANSWER);
    assert_eq!(rows[answers.count()].name, "Calculator");
}

#[test]
fn pressing_a_hotkey_gives_the_result_to_choose() {
    let held = Held::new(
        &(entry("app", "Photoshop", "keyword = \"ps\"\nhotkey = \"Alt+Shift+P\"")
            + &entry("command", "Restart", "hotkey = \"F9\"")
            + &format!("[[web.quicklinks]]\nname = \"Google\"\nkeyword = \"g\"\naddress = \"{GOOGLE}\"\nhotkey = \"Alt+G\"\n\n")
            + &format!("[[web.quicklinks]]\nname = \"Notes\"\naddress = \"{NOTES}\"\nhotkey = \"Alt+N\"\n")),
    );
    held.list(KIND_APP, &["Photoshop"]);
    held.list(KIND_COMMAND, &["Restart"]);

    let only = |hotkey: &str| -> Shown {
        let rows = held.press(&keys(hotkey));
        let [row] = &rows[..] else {
            panic!("{hotkey}: {rows:?}");
        };
        row.clone()
    };
    let photoshop = only("Alt+Shift+P");
    assert_eq!(photoshop, held.search("ps")[0]);
    let restart = only("F9");
    assert_eq!(
        (restart.kind, &*restart.locator),
        (KIND_COMMAND, "/Restart")
    );
    let google = only("Alt+G");
    assert_eq!((&*google.fill, google.choosable), ("g ", true));
    let notes = only("Alt+N");
    assert_eq!((&*notes.locator, &*notes.fill), (NOTES, ""));

    for nothing in ["Alt+X", "Alt+Space", "", "not keys"] {
        assert_eq!(held.press(&keys(nothing)), [], "{nothing}");
    }
}

#[test]
fn a_hotkey_counts_as_a_use_and_makes_no_pick() {
    let held = Held::new(&entry("app", "Zeta", "hotkey = \"F9\""));
    held.list(KIND_APP, &["Alpha", "Zeta"]);
    assert_eq!(held.search("a")[0].name, "Alpha");
    let zeta = held.press("F9").remove(0);
    let locator = &zeta.locator;
    // SAFETY: `locator` outlives the call, and no Query is given.
    assert!(unsafe {
        ferrolight_core_record_pick(
            held.core,
            ptr::null(),
            0,
            zeta.kind,
            locator.as_ptr(),
            locator.len(),
        )
    });
    assert_eq!(held.search("")[0].name, "Zeta");
    let learned = fs::read_to_string(held.folder.at("learned.txt")).unwrap();
    assert!(learned.contains("item\tapp\t") && !learned.contains("pick\t"));
}

#[test]
fn an_item_that_is_gone_is_named_and_kept_until_it_is_back() {
    let held = Held::new(
        &(entry("app", "Photoshop", "keyword = \"ps\"\nhotkey = \"F9\"")
            + &entry("settings", "Displays", "hotkey = \"F10\"")),
    );
    // Before the apps are listed nothing is known to be gone.
    let early = held.press("F9");
    assert_eq!(
        (&*early[0].name, &*early[0].locator),
        ("Photoshop", "/Photoshop")
    );
    assert!(early[0].choosable);
    assert!(!held.listed().0[0].5);

    held.list(KIND_APP, &["Notes"]);
    held.list(KIND_SETTINGS, &["Sound"]);
    let gone = held.press("F9");
    assert_eq!(gone[0].name, "Photoshop was not found");
    assert!(gone[0].note.contains("removed") && !gone[0].choosable);
    assert_eq!(held.press("F10")[0].name, "Displays was not found");
    assert!(held.listed().0[0].5);
    assert!(held.search("ps").iter().all(|row| row.name != "Photoshop"));

    held.list(KIND_APP, &["Notes", "Photoshop"]);
    assert_eq!(held.search("ps")[0].name, "Photoshop");
    assert!(held.press("F9")[0].choosable);
    assert!(!held.listed().0[0].5);
}

#[test]
fn keywords_and_hotkeys_are_added_changed_and_removed() {
    let held = Held::new("");
    held.list(KIND_APP, &["Photoshop", "Notes"]);
    assert_eq!(
        held.change(KIND_APP, "Photoshop", "ps", "shift+alt+p"),
        SAVED
    );
    let listed = |keyword: &str, hotkey: &str| {
        let (name, locator) = ("Photoshop".to_string(), "/Photoshop".to_string());
        (
            KIND_APP,
            name,
            locator,
            keyword.to_string(),
            hotkey.to_string(),
            false,
        )
    };
    let hotkey = keys("Alt+Shift+P");
    assert_eq!(held.listed(), (vec![listed("ps", &hotkey)], String::new()));
    assert_eq!(held.search("ps")[0].name, "Photoshop", "at once");

    assert_eq!(held.change(KIND_APP, "Notes", "PS", ""), INVALID);
    assert!(held.listed().1.contains("Photoshop"), "{}", held.listed().1);
    assert_eq!(held.change(KIND_APP, "Notes", "", &hotkey), INVALID);
    assert_eq!(held.change(KIND_QUICKLINK, "Notes", "n", ""), INVALID);
    assert_eq!(held.change(KIND_ANSWER, "Notes", "n", ""), INVALID);
    assert!(!held.listed().1.is_empty());
    assert_eq!(held.listed().0.len(), 1);

    assert_eq!(held.change(KIND_APP, "Photoshop", "pics", ""), SAVED);
    assert_eq!(held.listed().0, [listed("pics", "")]);
    assert_eq!(held.press(&hotkey), []);
    assert_eq!(held.change(KIND_APP, "Photoshop", "", ""), SAVED);
    assert_eq!(held.listed(), (vec![], String::new()));
    assert!(held
        .search("pics")
        .iter()
        .all(|row| row.name != "Photoshop"));

    // SAFETY: null is taken as said.
    unsafe {
        assert_eq!(ferrolight_core_change_item(held.core, ptr::null()), FAILED);
        let one = item(KIND_APP, "A", "/A", "a", "");
        assert_eq!(ferrolight_core_change_item(ptr::null_mut(), &one), FAILED);
        assert_eq!(ferrolight_settings_item_count(ptr::null()), 0);
        assert!(ferrolight_core_hotkey(ptr::null(), ptr::null(), 0).is_null());
        let bad = FerrolightItemKeys {
            keyword: [0xFF].as_ptr(),
            keyword_len: 1,
            ..one
        };
        assert_eq!(ferrolight_core_change_item(held.core, &bad), INVALID);
    }
}

#[test]
fn an_edit_to_the_file_is_followed() {
    let held = Held::new("");
    held.list(KIND_APP, &["Photoshop"]);
    let edited = entry("app", "Photoshop", "keyword = \"ps\"\nhotkey = \"F9\"");
    fs::write(held.folder.at("settings.toml"), edited).unwrap();
    // SAFETY: the core is live.
    assert!(unsafe { ferrolight_core_reload_settings(held.core) });
    assert_eq!(held.search("ps")[0].name, "Photoshop");
    assert_eq!(held.press("F9")[0].name, "Photoshop");
}

#[test]
fn a_quicklink_is_given_a_hotkey_and_keeps_it() {
    let held = Held::new("");
    let hotkey = "alt+shift+n";
    let link = FerrolightQuicklink {
        name: "Notes".as_ptr(),
        name_len: 5,
        keyword: ptr::null(),
        keyword_len: 0,
        address: NOTES.as_ptr(),
        address_len: NOTES.len(),
        hotkey: hotkey.as_ptr(),
        hotkey_len: hotkey.len(),
    };
    // SAFETY: `link` and the text it points at outlive the calls, and the
    // settings are freed once, after the last read.
    unsafe {
        let code = ferrolight_core_change_quicklink(held.core, ptr::null(), 0, &link);
        assert_eq!(code, SAVED);
        let settings = ferrolight_core_settings(held.core);
        let last = ferrolight_settings_quicklink_count(settings) - 1;
        let mut out = link;
        assert!(ferrolight_settings_quicklink(settings, last, &mut out));
        assert_eq!(text(out.hotkey, out.hotkey_len), keys("Alt+Shift+N"));
        assert!(ferrolight_settings_quicklink(settings, 0, &mut out));
        assert_eq!(text(out.hotkey, out.hotkey_len), "");
        ferrolight_settings_free(settings);
    }
    assert_eq!(held.press(&keys("Alt+Shift+N"))[0].locator, NOTES);
    // An Item cannot have it too.
    assert_eq!(held.change(KIND_FILE, "a.txt", "", hotkey), INVALID);
    assert!(held.listed().1.contains("Notes"));
}
