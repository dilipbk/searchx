//! The open windows through the boundary: where they stand in a list, what their
//! Scope says, and that nothing about them is kept (ADR 0022).

mod support;

use std::mem::MaybeUninit;
use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_free, ferrolight_core_hide_windows, ferrolight_core_new,
    ferrolight_core_record_pick, ferrolight_core_replace_items, ferrolight_core_search,
    ferrolight_core_set_data_directory, ferrolight_core_set_windows, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCore, FerrolightItem,
    FerrolightWindow,
};

use crate::support::TempFolder;

const KIND_APP: u32 = 0;
const KIND_SETTINGS: u32 = 5;
const KIND_SCOPE: u32 = 9;
const KIND_WINDOW: u32 = 12;
const HERE: u32 = 0;
const MINIMIZED: u32 = 1;
const ON_ANOTHER_DESKTOP: u32 = 2;

/// A Result read back: its Kind, name, note and window id, and whether choosing
/// it does anything.
type Shown = (u32, String, String, u64, bool);

fn text(pointer: *const u8, len: usize) -> String {
    if len == 0 {
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // its Results are freed, which they are not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("text from the boundary is UTF-8")
}

fn window(id: u64, title: &'static str, app: &'static str, place: u32) -> FerrolightWindow {
    FerrolightWindow {
        id,
        title: title.as_ptr(),
        title_len: title.len(),
        app_name: app.as_ptr(),
        app_name_len: app.len(),
        app: app.as_ptr(),
        app_len: app.len(),
        place,
    }
}

/// A core, and the data folder it keeps things in.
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
    fn new(settings: &str) -> Held {
        let folder = TempFolder::new("windows");
        fs::write(folder.at("settings.toml"), settings).unwrap();
        let core = ferrolight_core_new();
        let path = folder.text();
        // SAFETY: `path` outlives the call.
        assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
        let held = Held { core, folder };
        held.list(KIND_APP, &["Budget Planner", "My Budget"]);
        held.list(KIND_SETTINGS, &["Monthly Budget"]);
        held
    }

    fn list(&self, kind: u32, names: &[&str]) {
        let items: Vec<FerrolightItem> = names
            .iter()
            .map(|name| FerrolightItem {
                name: name.as_ptr(),
                name_len: name.len(),
                locator: name.as_ptr(),
                locator_len: name.len(),
            })
            .collect();
        // SAFETY: the Items and their text outlive the call.
        assert!(unsafe {
            ferrolight_core_replace_items(self.core, kind, items.as_ptr(), items.len())
        });
    }

    fn set(&self, windows: &[FerrolightWindow], current: u64) -> bool {
        // SAFETY: the windows and their text outlive the call.
        unsafe {
            ferrolight_core_set_windows(self.core, windows.as_ptr(), windows.len(), current, false)
        }
    }

    fn search(&self, query: &str) -> Vec<Shown> {
        // SAFETY: `query` outlives the call, and the Results are freed once, after
        // their text is copied.
        unsafe {
            let results = ferrolight_core_search(self.core, query.as_ptr(), query.len(), 50);
            let rows = (0..ferrolight_results_count(results))
                .map(|index| {
                    let mut row = MaybeUninit::uninit();
                    assert!(ferrolight_results_get(results, index, row.as_mut_ptr()));
                    let row = row.assume_init();
                    let (name, note) = (text(row.name, row.name_len), text(row.note, row.note_len));
                    (row.kind, name, note, row.window_id, row.choosable)
                })
                .collect();
            ferrolight_results_free(results);
            rows
        }
    }

    fn names(&self, query: &str) -> Vec<String> {
        let rows = self.search(query).into_iter();
        rows.map(|row| row.1).collect()
    }
}

fn some() -> Vec<FerrolightWindow> {
    vec![
        window(7, "Budget talk - Zoom", "Zoom", HERE),
        window(8, "Budget 2027 - Excel", "Excel", HERE),
        window(9, "", "Calculator", MINIMIZED),
        window(10, "Notes on budget", "Notes", ON_ANOTHER_DESKTOP),
    ]
}

#[test]
fn a_window_comes_after_the_apps_and_settings_pages_and_before_nothing_typed() {
    let held = Held::new("");
    assert!(held.set(&some(), 7));

    assert_eq!(
        held.names("budget"),
        [
            "Budget Planner",
            "My Budget",
            "Monthly Budget",
            "Budget 2027",
            "Notes on budget"
        ]
    );
    assert_eq!(held.names(""), [""; 0]);
}

#[test]
fn a_window_comes_before_the_files_that_match_as_well_and_after_better_ones() {
    let held = Held::new("");
    for name in ["Budget.txt", "Old budget.txt"] {
        fs::write(held.folder.at(name), "").unwrap();
    }
    let path = held.folder.text();
    // SAFETY: the path outlives the call.
    let code = unsafe {
        ferrolight_ffi::ferrolight_core_index_folder(
            held.core,
            path.as_ptr(),
            path.len(),
            ptr::null(),
            0,
        )
    };
    assert_eq!(code, 0);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !held
        .names("budget")
        .iter()
        .any(|name| name == "Old budget.txt")
    {
        assert!(std::time::Instant::now() < deadline, "the files are found");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    held.list(KIND_APP, &[]);
    held.list(KIND_SETTINGS, &[]);
    assert!(held.set(&[window(1, "My budget", "Notes", HERE)], 0));

    assert_eq!(
        held.names("budget"),
        ["Budget.txt", "My budget", "Old budget.txt"]
    );
}

#[test]
fn their_scope_lists_them_all_and_finds_them_by_their_app() {
    let held = Held::new("");
    assert!(held.set(&some(), 7));

    let row = |name: &str, note: &str, id| (KIND_WINDOW, name.into(), note.into(), id, true);
    assert_eq!(
        held.search("/window "),
        [
            row("Budget 2027", "Excel", 8),
            row("Calculator", "Open window · Minimized", 9),
            row("Notes on budget", "Notes · On another desktop", 10),
            row("Budget talk", "Zoom", 7),
        ]
    );
    assert_eq!(held.names("/windows excel"), ["Budget 2027"]);
    assert_eq!(held.names("/window nothing"), [""; 0]);
    assert!(held
        .search("wind")
        .iter()
        .any(|row| row.0 == KIND_SCOPE && row.1 == "Open windows"));
}

#[test]
fn their_scope_says_when_none_is_open_and_offers_to_ask_when_they_are_hidden() {
    let held = Held::new("");
    let [(kind, name, _, id, choosable)] = &held.search("/window ")[..] else {
        panic!("one notice");
    };
    assert_eq!(
        (*kind, name.as_str(), *id, *choosable),
        (KIND_WINDOW, "No open windows", 0, false)
    );

    assert!(held.set(&some(), 7));
    // SAFETY: the core is live; null is ignored.
    unsafe {
        ferrolight_core_hide_windows(held.core);
        ferrolight_core_hide_windows(ptr::null_mut());
    }
    for query in ["/window ", "/window budget"] {
        let [(kind, name, _, id, choosable)] = &held.search(query)[..] else {
            panic!("one offer");
        };
        assert_eq!(
            (*kind, name.as_str(), *id, *choosable),
            (KIND_WINDOW, "Let Ferrolight list your windows", 0, true)
        );
    }
    assert!(held.search("budget").iter().all(|row| row.0 != KIND_WINDOW));

    assert!(held.set(&some(), 7));
    assert_eq!(held.names("/window ").len(), 4);
}

#[test]
fn switched_off_only_their_scope_finds_them() {
    let held = Held::new("[windows]\nshow_in_search = false\n");
    assert!(held.set(&some(), 7));

    assert!(held.search("budget").iter().all(|row| row.0 != KIND_WINDOW));
    assert_eq!(held.names("/window budget").len(), 3);
}

#[test]
fn nothing_about_a_window_is_kept() {
    let held = Held::new("");
    assert!(held.set(&some(), 7));
    let (query, locator) = ("budget 2027", "Excel");
    // SAFETY: the text outlives the call.
    let recorded = unsafe {
        ferrolight_core_record_pick(
            held.core,
            query.as_ptr(),
            query.len(),
            KIND_WINDOW,
            locator.as_ptr(),
            locator.len(),
        )
    };
    assert!(!recorded);
    for file in fs::read_dir(held.folder.at("")).unwrap() {
        let path = file.unwrap().path();
        let kept = fs::read(&path).unwrap();
        let kept = String::from_utf8_lossy(&kept).to_lowercase();
        assert!(!kept.contains("budget 2027"), "{}", path.display());
    }
}

#[test]
fn what_cannot_be_read_changes_nothing() {
    let held = Held::new("");
    assert!(held.set(&some(), 7));
    assert!(!held.set(&[window(0, "No id", "App", HERE)], 0));
    assert!(!held.set(&[window(1, "No place", "App", 3)], 0));
    // SAFETY: null with a count, and a null core, are refused.
    unsafe {
        assert!(!ferrolight_core_set_windows(
            held.core,
            ptr::null(),
            1,
            0,
            false
        ));
        assert!(!ferrolight_core_set_windows(
            ptr::null_mut(),
            ptr::null(),
            0,
            0,
            false
        ));
    }
    assert_eq!(held.names("/window ").len(), 4);
}

#[test]
fn their_scope_lists_every_one_however_many_are_open() {
    let held = Held::new("");
    let many: Vec<_> = (1..=60)
        .map(|id| window(id, "Notes", "App", HERE))
        .collect();
    assert!(held.set(&many, 1));

    let listed = held.search("/window ");
    assert_eq!(listed.len(), 60);
    assert_eq!(listed[59].3, 1, "the one in use is last");
}

#[test]
fn a_window_takes_nothing_else_out_of_the_list() {
    let held = Held::new("");
    held.list(KIND_APP, &["Photoshop"]);
    assert_eq!(held.names("phsp"), ["Photoshop"]);
    assert!(held.set(&[window(1, "notes-phsp-old", "Notes", HERE)], 0));
    assert_eq!(held.names("phsp"), ["notes-phsp-old", "Photoshop"]);
}
