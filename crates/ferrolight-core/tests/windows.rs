//! The open windows: how they are found, in what order, and what is said of each
//! (ADR 0022).

use ferrolight_core::{OpenWindow, OpenWindows, Tier, WindowPlace};

use WindowPlace::{Here, Minimized, OnAnotherDesktop};

fn window(id: u64, title: &str, app_name: &str, place: WindowPlace) -> OpenWindow {
    OpenWindow {
        id,
        title: title.to_string(),
        app_name: app_name.to_string(),
        app: format!("at:{app_name}"),
        place,
    }
}

/// Windows with these ids and places, each titled by its id.
fn placed(windows: &[(u64, WindowPlace)]) -> Vec<OpenWindow> {
    let windows = windows.iter();
    windows
        .map(|(id, place)| window(*id, &format!("Window {id}"), "App", *place))
        .collect()
}

/// A person in their mail, with other windows behind it.
fn open() -> OpenWindows {
    let mut open = OpenWindows::default();
    open.replace(
        vec![
            window(1, "Inbox - Google Chrome", "Google Chrome", Here),
            window(2, "budget 2027.xlsx - Excel", "Excel", Here),
            window(
                3,
                "Inbox zero guide - Google Chrome",
                "Google Chrome",
                Minimized,
            ),
            window(4, "", "Calculator", Here),
            window(5, "Trip budget", "Notes", OnAnotherDesktop),
        ],
        Some(1),
        false,
    );
    open
}

fn ids<T>(found: &[(&OpenWindow, T)]) -> Vec<u64> {
    found.iter().map(|(window, _)| window.id).collect()
}

#[test]
fn with_nothing_typed_the_one_before_comes_first_and_the_one_in_use_last() {
    let open = open();
    let all = open.in_scope("  ");
    assert_eq!(ids(&all), [2, 4, 3, 5, 1]);
    assert!(all.iter().all(|(_, tier)| tier.is_none()));
}

#[test]
fn a_title_loses_its_apps_name_and_what_no_one_sees() {
    let titled = |title: &str, app: &str| {
        let mut open = OpenWindows::default();
        open.replace(vec![window(1, title, app, Here)], None, false);
        open.get(1).unwrap().title.clone()
    };
    for (title, app, shown) in [
        ("Inbox - Google Chrome", "Google Chrome", "Inbox"),
        ("main.rs — core — Zed", "Zed", "main.rs — core"),
        ("News – Firefox", "Firefox", "News"),
        (
            "News - Work - Microsoft\u{200B} Edge",
            "Microsoft Edge",
            "News - Work",
        ),
        ("two\nlines\t here", "Notes", "two lines here"),
        ("Excel", "Excel", "Excel"),
        ("My-Excel", "Excel", "My-Excel"),
        (" - Excel", "Excel", "- Excel"),
        ("", "Calculator", "Calculator"),
        ("\u{200E} ", "Calculator", "Calculator"),
        ("Untitled", "", "Untitled"),
    ] {
        assert_eq!(titled(title, app), shown, "{title:?} of {app:?}");
    }
}

#[test]
fn an_ordinary_query_finds_titles_alone_and_never_the_one_in_use() {
    let open = open();
    let found = open.in_ordinary_search("budget");
    assert_eq!(ids(&found), [2, 5]);
    assert_eq!(found[0].1, Tier::NamePrefix);
    assert_eq!(found[1].1, Tier::WordPrefix);
    assert_eq!(ids(&open.in_ordinary_search("inbox")), [3]);
    for none in ["chrome", "calc", "bgt", "", " "] {
        assert_eq!(ids(&open.in_ordinary_search(none)), [0; 0], "{none:?}");
    }
}

#[test]
fn an_ordinary_query_finds_three_windows_at_most() {
    let mut open = OpenWindows::default();
    open.replace(
        placed(&[(1, Here), (2, Here), (3, Here), (4, Here), (5, Here)]),
        Some(1),
        false,
    );
    assert_eq!(ids(&open.in_ordinary_search("window")), [2, 3, 4]);
}

#[test]
fn within_the_scope_the_apps_name_counts_and_a_loose_match_only_alone() {
    let open = open();
    assert_eq!(ids(&open.in_scope("chrome")), [3, 1]);
    assert_eq!(ids(&open.in_scope("chrome guide")), [3]);
    assert_eq!(ids(&open.in_scope("calc")), [4]);
    assert_eq!(ids(&open.in_scope("bgt")), [2, 5]);
    assert_eq!(ids(&open.in_scope("nothing like it")), [0; 0]);
}

#[test]
fn a_window_out_of_sight_keeps_its_place_by_use() {
    let mut open = OpenWindows::default();
    let order = |open: &OpenWindows| ids(&open.in_scope(""));
    open.replace(placed(&[(1, Here), (2, Here), (3, Here)]), None, false);
    assert_eq!(order(&open), [1, 2, 3]);

    // 2 is minimized, then 3 used: the system puts 2 at the end.
    open.replace(placed(&[(3, Here), (1, Here), (2, Minimized)]), None, false);
    assert_eq!(order(&open), [3, 2, 1]);

    // Gone to another desktop, where 4 opens and is used.
    let away = [
        (4, Here),
        (1, OnAnotherDesktop),
        (2, Minimized),
        (3, OnAnotherDesktop),
    ];
    open.replace(placed(&away), Some(4), false);
    assert_eq!(order(&open), [3, 2, 1, 4]);

    // Back, in 1; 3 was closed meanwhile.
    open.replace(
        placed(&[(1, Here), (2, Minimized), (4, OnAnotherDesktop)]),
        Some(1),
        false,
    );
    assert_eq!(order(&open), [4, 2, 1]);
    assert!(open.get(3).is_none());
}

#[test]
fn one_never_seen_in_sight_comes_last() {
    let mut open = OpenWindows::default();
    open.replace(placed(&[(9, Minimized), (1, Here)]), None, false);
    assert_eq!(ids(&open.in_scope("")), [1, 9]);
}

#[test]
fn a_system_that_orders_every_desktop_is_followed_on_all_of_them() {
    let mut open = OpenWindows::default();
    let order = |open: &OpenWindows| ids(&open.in_scope(""));
    // 2 was used on another desktop just before 1; 3 is long unused on this one.
    open.replace(
        placed(&[(1, Here), (2, OnAnotherDesktop), (3, Here)]),
        Some(1),
        true,
    );
    assert_eq!(order(&open), [2, 3, 1]);

    // Since it was last read, 3 was used and then 2, and 4 was opened and minimized.
    open.replace(
        placed(&[
            (2, Here),
            (3, OnAnotherDesktop),
            (1, OnAnotherDesktop),
            (4, Minimized),
        ]),
        Some(2),
        true,
    );
    assert_eq!(order(&open), [3, 1, 4, 2]);
}

#[test]
fn one_without_any_name_still_has_words() {
    let mut open = OpenWindows::default();
    open.replace(
        vec![
            window(1, "", "", Here),
            window(2, "Microsoft Edge", "Microsoft\u{200B} Edge", Here),
        ],
        None,
        false,
    );
    assert_eq!(open.get(1).unwrap().title, "Untitled window");
    let edge = open.get(2).unwrap();
    assert_eq!(edge.title, edge.app_name);
}
