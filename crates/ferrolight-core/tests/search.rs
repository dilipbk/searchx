//! Ranking behaviour of the core, observed only through `Core::search`.

use ferrolight_core::{Core, Item, Kind, Tier};

fn core_with_apps(names: &[&str]) -> Core {
    let core = Core::new();
    for name in names {
        core.add(Item {
            kind: Kind::App,
            name: (*name).to_string(),
            locator: String::new(),
        });
    }
    core
}

/// The names and Tiers of the Results for a Query, in ranked order.
fn ranked(core: &Core, query: &str) -> Vec<(String, Tier)> {
    core.search(query, 50)
        .into_iter()
        .map(|result| (result.name, result.tier.expect("a Query has Tiers")))
        .collect()
}

fn hit(name: &str, tier: Tier) -> (String, Tier) {
    (name.to_string(), tier)
}

#[test]
fn a_query_equal_to_an_items_name_is_an_exact_name_match() {
    let core = core_with_apps(&["Safari", "Notes"]);

    assert_eq!(ranked(&core, "Safari"), [hit("Safari", Tier::ExactName)]);
}

#[test]
fn an_exact_name_match_ignores_case() {
    let core = core_with_apps(&["Safari", "Notes"]);

    assert_eq!(ranked(&core, "safari"), [hit("Safari", Tier::ExactName)]);
}

#[test]
fn a_name_starting_with_the_query_is_a_name_prefix_match() {
    let core = core_with_apps(&["Safari", "Notes", "Visual Studio Code"]);

    assert_eq!(ranked(&core, "saf"), [hit("Safari", Tier::NamePrefix)]);
    assert_eq!(
        ranked(&core, "visual st"),
        [hit("Visual Studio Code", Tier::NamePrefix)]
    );
}

#[test]
fn an_exact_name_ranks_above_a_name_prefix_whatever_order_items_were_added() {
    let core = core_with_apps(&["Notes Helper", "Notes"]);

    assert_eq!(
        ranked(&core, "notes"),
        [
            hit("Notes", Tier::ExactName),
            hit("Notes Helper", Tier::NamePrefix),
        ]
    );
}

#[test]
fn a_later_word_starting_with_the_query_is_a_word_prefix_match() {
    let core = core_with_apps(&["Visual Studio Code", "Safari"]);

    assert_eq!(
        ranked(&core, "code"),
        [hit("Visual Studio Code", Tier::WordPrefix)]
    );
}

#[test]
fn words_start_after_punctuation_at_camel_case_humps_and_where_digits_begin() {
    let core = core_with_apps(&["quarterly-report_final.pdf", "GitHub Desktop", "report2024"]);

    assert_eq!(
        ranked(&core, "final"),
        [hit("quarterly-report_final.pdf", Tier::WordPrefix)]
    );
    assert_eq!(
        ranked(&core, "pdf"),
        [hit("quarterly-report_final.pdf", Tier::WordPrefix)]
    );
    assert_eq!(
        ranked(&core, "hub"),
        [hit("GitHub Desktop", Tier::WordPrefix)]
    );
    assert_eq!(ranked(&core, "2024"), [hit("report2024", Tier::WordPrefix)]);
}

#[test]
fn a_query_that_begins_the_first_letters_of_the_words_is_an_initials_match() {
    let core = core_with_apps(&["Visual Studio Code", "GitHub Desktop", "Safari"]);

    assert_eq!(
        ranked(&core, "vsc"),
        [hit("Visual Studio Code", Tier::Initials)]
    );
    assert_eq!(
        ranked(&core, "vs"),
        [hit("Visual Studio Code", Tier::Initials)]
    );
    assert_eq!(ranked(&core, "gh"), [hit("GitHub Desktop", Tier::Initials)]);
    assert_eq!(
        ranked(&core, "ghd"),
        [hit("GitHub Desktop", Tier::Initials)]
    );
}

#[test]
fn initials_count_every_word_of_the_name_however_many_there_are() {
    let core = core_with_apps(&["Alpha Beta Charlie Delta Echo Foxtrot"]);

    assert_eq!(
        ranked(&core, "abcdef"),
        [hit("Alpha Beta Charlie Delta Echo Foxtrot", Tier::Initials)]
    );
    // The seventh letter is not an initial, but it comes right after the sixth.
    assert_eq!(
        ranked(&core, "abcdefx"),
        [hit("Alpha Beta Charlie Delta Echo Foxtrot", Tier::Loose)]
    );
}

#[test]
fn a_query_longer_than_the_initials_is_not_an_initials_match() {
    let core = core_with_apps(&["Visual Studio Code"]);

    assert_eq!(
        ranked(&core, "vsco"),
        [hit("Visual Studio Code", Tier::Loose)]
    );
}

#[test]
fn initials_are_matched_on_the_folded_name() {
    let core = core_with_apps(&["Écran Partagé", "नमस्ते दुनिया"]);

    assert_eq!(ranked(&core, "ep"), [hit("Écran Partagé", Tier::Initials)]);
    assert_eq!(ranked(&core, "नद"), [hit("नमस्ते दुनिया", Tier::Initials)]);
    // Both letters start with the same byte in UTF-8, but क is not an initial.
    assert_eq!(ranked(&core, "नक"), []);
}

#[test]
fn a_query_inside_a_word_is_a_substring_match() {
    let core = core_with_apps(&["Visual Studio Code", "Safari"]);

    assert_eq!(
        ranked(&core, "udio"),
        [hit("Visual Studio Code", Tier::Substring)]
    );
}

#[test]
fn a_query_whose_letters_start_words_or_follow_closely_is_a_loose_match() {
    let core = core_with_apps(&["Visual Studio Code", "Safari"]);

    assert_eq!(
        ranked(&core, "vsdc"),
        [hit("Visual Studio Code", Tier::Loose)]
    );
}

#[test]
fn a_loose_word_starts_where_a_word_of_the_name_starts() {
    let core = core_with_apps(&["Quarterly Taxes", "SqlServerTransactionLogs.yaml"]);

    assert_eq!(
        ranked(&core, "qrtrly"),
        [hit("Quarterly Taxes", Tier::Loose)]
    );
    assert_eq!(ranked(&core, "uartrly"), []);
}

#[test]
fn a_loose_word_skips_at_most_three_letters_unless_it_reaches_the_start_of_a_word() {
    let core = core_with_apps(&["Configuration Manager"]);

    assert_eq!(
        ranked(&core, "cfg"),
        [hit("Configuration Manager", Tier::Loose)]
    );
    assert_eq!(
        ranked(&core, "cfgmngr"),
        [hit("Configuration Manager", Tier::Loose)]
    );
    // The g is four letters after the c, and not at the start of a word.
    assert_eq!(ranked(&core, "cgm"), []);
}

#[test]
fn a_loose_match_works_on_folded_names_beyond_ascii() {
    let core = core_with_apps(&["Écran Partagé", "नमस्ते दुनिया"]);

    assert_eq!(
        ranked(&core, "ecrn prtg"),
        [hit("Écran Partagé", Tier::Loose)]
    );
    assert_eq!(ranked(&core, "crn"), []);
    assert_eq!(ranked(&core, "नस्त दनय"), [hit("नमस्ते दुनिया", Tier::Loose)]);
    assert_eq!(ranked(&core, "मत"), []);
}

#[test]
fn a_loose_word_that_starts_with_punctuation_may_start_anywhere() {
    let core = core_with_apps(&[".gitignore"]);

    assert_eq!(ranked(&core, ".gtgnr"), [hit(".gitignore", Tier::Loose)]);
}

#[test]
fn long_abbreviated_queries_are_loose_matches_in_any_word_order() {
    let core = core_with_apps(&[
        "Northwind QBR Presentation v12.key",
        "Meeting Notes - Offsite 2025.docx",
        "Sydney Trip Itinerary March.pdf",
    ]);

    for (query, name) in [
        (
            "nrthwnd qbr presentation v12",
            "Northwind QBR Presentation v12.key",
        ),
        (
            "mtg notes offsite 2025",
            "Meeting Notes - Offsite 2025.docx",
        ),
        ("offste mtg", "Meeting Notes - Offsite 2025.docx"),
        ("sydny trip itinry march", "Sydney Trip Itinerary March.pdf"),
    ] {
        assert_eq!(ranked(&core, query), [hit(name, Tier::Loose)], "{query}");
    }
}

#[test]
fn a_sentence_is_not_a_loose_match_of_a_long_name_that_merely_holds_its_letters() {
    let core = core_with_apps(&[
        "AutoAssetDescriptors_Entry_com.apple.MobileAsset.UAF.Siri.\
         HomeWorkflowSafetyTranslationEntityHistoryDynamicSystemTodayData_\
         generic_1.33.81916.13.205203_0.state",
        "AutoAssetLocker_Entry_com.apple.MobileAsset.UAF.Siri.\
         HomeWorkflowSafetyTranslationEntityHistoryDynamicSystemTodayData_\
         generic_1.33.81916.13.205203_0.state",
    ]);

    assert_eq!(ranked(&core, "how is the weather in the sydney today"), []);
}

#[test]
fn loose_matches_are_left_out_when_any_item_matches_better() {
    let core = core_with_apps(&[
        "Microsoft Remote Desktop Connection Assistant for Enterprise Deployment",
        "Safari Technology Preview",
        "Safari",
    ]);

    assert_eq!(
        ranked(&core, "saf"),
        [
            hit("Safari", Tier::NamePrefix),
            hit("Safari Technology Preview", Tier::NamePrefix),
        ]
    );
}

#[test]
fn a_substring_match_is_enough_to_leave_loose_matches_out() {
    let core = core_with_apps(&["Color Debugger", "Barcode Scanner"]);

    assert_eq!(
        ranked(&core, "code"),
        [hit("Barcode Scanner", Tier::Substring)]
    );
}

#[test]
fn loose_matches_are_shown_in_ranked_order_when_nothing_better_matched() {
    let core = core_with_apps(&["quarterly report", "Safari", "Quarterly Taxes"]);

    assert_eq!(
        ranked(&core, "qrtrly"),
        [
            hit("Quarterly Taxes", Tier::Loose),
            hit("quarterly report", Tier::Loose),
        ]
    );
}

#[test]
fn a_limit_larger_than_the_better_matches_is_not_filled_up_with_loose_ones() {
    let core = core_with_apps(&[
        "Sales Forecast",
        "Microsoft Remote Desktop Connection Assistant for Enterprise Deployment",
        "Safari Technology Preview",
        "Safari",
    ]);

    let names = |limit: usize| -> Vec<(String, Tier)> {
        core.search("saf", limit)
            .into_iter()
            .map(|result| (result.name, result.tier.expect("a Query has Tiers")))
            .collect()
    };

    let both_safaris = [
        hit("Safari", Tier::NamePrefix),
        hit("Safari Technology Preview", Tier::NamePrefix),
    ];
    assert_eq!(names(3), both_safaris);
    assert_eq!(names(4), both_safaris);
    assert_eq!(names(usize::MAX), both_safaris);
    assert_eq!(names(1), [hit("Safari", Tier::NamePrefix)]);
}

#[test]
fn the_limit_keeps_the_best_loose_matches_when_nothing_better_matched() {
    let core = core_with_apps(&["quarterly report", "Safari", "Quarterly Taxes"]);

    let best_one: Vec<(String, Tier)> = core
        .search("qrtrly", 1)
        .into_iter()
        .map(|result| (result.name, result.tier.expect("a Query has Tiers")))
        .collect();

    assert_eq!(best_one, [hit("Quarterly Taxes", Tier::Loose)]);
}

/// 200,000 Items, enough to be scanned in parallel parts: every one a Loose match
/// for "saf" except the one at `better`'s position, if any, which has its name.
fn many_loose_matches_and(better: Option<(usize, &str)>) -> Core {
    let core = Core::new();
    for position in 0..200_000 {
        let name = match better {
            Some((at, name)) if at == position => name,
            _ => "Sales Forecast",
        };
        core.add(Item {
            kind: Kind::App,
            name: name.to_string(),
            locator: String::new(),
        });
    }
    core
}

#[test]
fn one_better_match_anywhere_in_a_large_core_leaves_every_loose_match_out() {
    for (name, tier) in [
        ("Safari", Tier::NamePrefix),
        ("Stocks And Funds", Tier::Initials),
    ] {
        for at in [0, 100_000, 199_999] {
            let core = many_loose_matches_and(Some((at, name)));

            assert_eq!(
                ranked(&core, "saf"),
                [hit(name, tier)],
                "with {name} at position {at}"
            );
        }
    }
}

#[test]
fn a_large_core_with_only_loose_matches_still_shows_them() {
    let core = many_loose_matches_and(None);

    assert_eq!(
        ranked(&core, "saf"),
        vec![hit("Sales Forecast", Tier::Loose); 50]
    );
}

#[test]
fn a_better_tier_always_ranks_above_a_worse_one() {
    // Added worst first, so insertion order cannot explain the ranking. Loose is
    // left out: it is never shown beside a better Tier.
    let core = core_with_apps(&[
        "Barcode Scanner",
        "Copy Of Desktop Entries",
        "Visual Studio Code",
        "Codex",
        "Code",
    ]);

    assert_eq!(
        ranked(&core, "code"),
        [
            hit("Code", Tier::ExactName),
            hit("Codex", Tier::NamePrefix),
            hit("Visual Studio Code", Tier::WordPrefix),
            hit("Copy Of Desktop Entries", Tier::Initials),
            hit("Barcode Scanner", Tier::Substring),
        ]
    );
}

#[test]
fn accents_are_ignored_so_cafe_is_an_exact_name_match_for_cafe_with_an_accent() {
    let core = core_with_apps(&["Café"]);

    assert_eq!(ranked(&core, "cafe"), [hit("Café", Tier::ExactName)]);
}

#[test]
fn accents_are_ignored_when_the_name_is_stored_decomposed_as_macos_stores_file_names() {
    // "Cafe" followed by U+0301 COMBINING ACUTE ACCENT.
    let core = core_with_apps(&["Cafe\u{0301}"]);

    assert_eq!(
        ranked(&core, "cafe"),
        [hit("Cafe\u{0301}", Tier::ExactName)]
    );
    assert_eq!(
        ranked(&core, "café"),
        [hit("Cafe\u{0301}", Tier::ExactName)]
    );
}

#[test]
fn indic_vowel_signs_are_part_of_the_letter_and_are_not_ignored() {
    // "कि" is KA followed by the vowel sign I; it is a different syllable from "क".
    let core = core_with_apps(&["कि"]);

    assert_eq!(ranked(&core, "क"), [hit("कि", Tier::NamePrefix)]);
}

#[test]
fn a_devanagari_query_finds_a_devanagari_name() {
    let core = core_with_apps(&["नमस्ते", "Safari"]);

    assert_eq!(ranked(&core, "नमस्ते"), [hit("नमस्ते", Tier::ExactName)]);
    assert_eq!(ranked(&core, "नम"), [hit("नमस्ते", Tier::NamePrefix)]);
}

#[test]
fn a_cjk_query_finds_a_cjk_name() {
    let core = core_with_apps(&["微信", "Safari"]);

    assert_eq!(ranked(&core, "微信"), [hit("微信", Tier::ExactName)]);
    assert_eq!(ranked(&core, "微"), [hit("微信", Tier::NamePrefix)]);
}

#[test]
fn full_width_latin_matches_ordinary_latin() {
    let core = core_with_apps(&["file", "Safari"]);

    assert_eq!(ranked(&core, "ｆｉｌｅ"), [hit("file", Tier::ExactName)]);
}

#[test]
fn a_word_does_not_start_inside_a_devanagari_conjunct() {
    // "क्षमा" joins KA and SSA with a virama; "षमा" is inside the word, not a word of its own.
    let core = core_with_apps(&["क्षमा"]);

    assert_eq!(ranked(&core, "षमा"), [hit("क्षमा", Tier::Substring)]);
}

#[test]
fn query_words_in_any_order_are_a_word_prefix_match() {
    let core = core_with_apps(&["Visual Studio Code", "Safari"]);

    assert_eq!(
        ranked(&core, "code visual"),
        [hit("Visual Studio Code", Tier::WordPrefix)]
    );
}

#[test]
fn query_words_in_any_order_that_are_only_inside_words_are_a_substring_match() {
    let core = core_with_apps(&["Visual Studio Code", "Safari"]);

    assert_eq!(
        ranked(&core, "ode udio"),
        [hit("Visual Studio Code", Tier::Substring)]
    );
    // One Query word starts a word, the other is only inside one.
    assert_eq!(
        ranked(&core, "code isua"),
        [hit("Visual Studio Code", Tier::Substring)]
    );
}

#[test]
fn a_whole_query_that_starts_the_name_is_a_name_prefix_even_with_several_words() {
    let core = core_with_apps(&["Visual Studio Code"]);

    assert_eq!(
        ranked(&core, "visual studio"),
        [hit("Visual Studio Code", Tier::NamePrefix)]
    );
}

#[test]
fn query_words_in_any_order_are_a_loose_match() {
    let core = core_with_apps(&["Visual Studio Code", "Safari"]);

    assert_eq!(
        ranked(&core, "cde vsl"),
        [hit("Visual Studio Code", Tier::Loose)]
    );
}

#[test]
fn within_a_tier_shorter_names_rank_first() {
    let core = core_with_apps(&["Notes Pro", "Notebook", "Notes"]);

    assert_eq!(
        ranked(&core, "note"),
        [
            hit("Notes", Tier::NamePrefix),
            hit("Notebook", Tier::NamePrefix),
            hit("Notes Pro", Tier::NamePrefix),
        ]
    );
}

#[test]
fn within_a_tier_names_of_equal_length_rank_alphabetically_ignoring_case() {
    let core = core_with_apps(&["Nova", "note", "Node"]);

    assert_eq!(
        ranked(&core, "no"),
        [
            hit("Node", Tier::NamePrefix),
            hit("note", Tier::NamePrefix),
            hit("Nova", Tier::NamePrefix),
        ]
    );
}

#[test]
fn names_that_differ_only_in_case_keep_the_order_they_were_added_in() {
    let lower_first = core_with_apps(&["notes", "NOTES"]);
    let upper_first = core_with_apps(&["NOTES", "notes"]);

    assert_eq!(
        ranked(&lower_first, "notes"),
        [hit("notes", Tier::ExactName), hit("NOTES", Tier::ExactName)]
    );
    assert_eq!(
        ranked(&upper_first, "notes"),
        [hit("NOTES", Tier::ExactName), hit("notes", Tier::ExactName)]
    );
}

#[test]
fn the_same_query_always_gives_the_same_order() {
    let core = core_with_apps(&["Notes Pro", "notes", "Notebook", "NOTES", "Nova", "Node"]);

    let first = ranked(&core, "no");
    for _ in 0..10 {
        assert_eq!(ranked(&core, "no"), first);
    }
}

#[test]
fn an_empty_or_blank_query_finds_nothing() {
    let core = core_with_apps(&["Safari", "Notes"]);

    assert_eq!(ranked(&core, ""), []);
    assert_eq!(ranked(&core, "   "), []);
    assert_eq!(ranked(&core, "\t\n"), []);
}

#[test]
fn extra_spaces_around_and_between_query_words_do_not_change_the_tier() {
    let core = core_with_apps(&["Safari", "Visual Studio Code"]);

    assert_eq!(ranked(&core, " safari "), [hit("Safari", Tier::ExactName)]);
    assert_eq!(
        ranked(&core, "visual   studio"),
        [hit("Visual Studio Code", Tier::NamePrefix)]
    );
}

#[test]
fn a_query_that_matches_no_name_finds_nothing() {
    let core = core_with_apps(&["Safari", "Notes", "Visual Studio Code"]);

    assert_eq!(ranked(&core, "zzz"), []);
}

#[test]
fn the_limit_keeps_the_best_results_in_ranked_order() {
    // Added worst first, so the first Items found are not the best ones.
    let core = core_with_apps(&[
        "Color Debugger",
        "Barcode Scanner",
        "Visual Studio Code",
        "Codex",
        "Code",
    ]);

    let best_two: Vec<(String, Tier)> = core
        .search("code", 2)
        .into_iter()
        .map(|result| (result.name, result.tier.expect("a Query has Tiers")))
        .collect();

    assert_eq!(
        best_two,
        [hit("Code", Tier::ExactName), hit("Codex", Tier::NamePrefix)]
    );
    assert_eq!(core.search("code", 0).len(), 0);
}

#[test]
fn the_limit_keeps_the_best_results_within_a_tier_too() {
    let core = core_with_apps(&["Big Nova", "Big Note", "Big Node"]);

    let best_two: Vec<(String, Tier)> = core
        .search("no", 2)
        .into_iter()
        .map(|result| (result.name, result.tier.expect("a Query has Tiers")))
        .collect();

    assert_eq!(
        best_two,
        [
            hit("Big Node", Tier::WordPrefix),
            hit("Big Note", Tier::WordPrefix)
        ]
    );
}

#[test]
fn a_core_with_many_items_ranks_the_same_way_as_a_small_one() {
    // 200,000 Items. Every 25th is "My Notes 7999" counting down to "My Notes 0000",
    // so the best of them come last; another WordPrefix match sits in the middle
    // and the ExactName match is the very last Item. Everything else does not match.
    let core = Core::new();
    for position in 0..200_000 {
        let name = match position {
            100_001 => "Meeting Notes".to_string(),
            199_999 => "Notes".to_string(),
            p if p % 25 == 0 => format!("My Notes {:04}", 7_999 - p / 25),
            _ => "filler item".to_string(),
        };
        core.add(Item {
            kind: Kind::App,
            name,
            locator: String::new(),
        });
    }

    let mut expected = vec![
        hit("Notes", Tier::ExactName),
        // As long as "My Notes 0000", and first alphabetically.
        hit("Meeting Notes", Tier::WordPrefix),
    ];
    expected.extend((0..48).map(|n| hit(&format!("My Notes {n:04}"), Tier::WordPrefix)));
    assert_eq!(ranked(&core, "notes"), expected);
    assert_eq!(
        ranked(&core, "meeting"),
        [hit("Meeting Notes", Tier::NamePrefix)]
    );
    let expected: Vec<(String, Tier)> = (0..50)
        .map(|n| hit(&format!("My Notes {n:04}"), Tier::NamePrefix))
        .collect();
    assert_eq!(ranked(&core, "my notes"), expected);
    assert_eq!(
        ranked(&core, "my notes 7999"),
        [hit("My Notes 7999", Tier::ExactName)]
    );
}

#[test]
fn a_limit_larger_than_the_number_of_items_returns_every_match_in_ranked_order() {
    let core = core_with_apps(&["Safari Technology Preview", "Safari"]);

    let every: Vec<(String, Tier)> = core
        .search("saf", usize::MAX)
        .into_iter()
        .map(|result| (result.name, result.tier.expect("a Query has Tiers")))
        .collect();

    assert_eq!(
        every,
        [
            hit("Safari", Tier::NamePrefix),
            hit("Safari Technology Preview", Tier::NamePrefix),
        ]
    );
}

#[test]
fn a_result_carries_the_locator_of_its_item() {
    let core = Core::new();
    core.add(Item {
        kind: Kind::App,
        name: "Safari".to_string(),
        locator: "/Applications/Safari.app".to_string(),
    });

    let results = core.search("saf", 50);

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].locator, "/Applications/Safari.app");
}

#[test]
fn a_query_matches_only_the_name_never_the_locator() {
    let core = Core::new();
    core.add(Item {
        kind: Kind::App,
        name: "Terminal".to_string(),
        locator: "/System/Applications/Utilities/Terminal.app".to_string(),
    });

    assert_eq!(ranked(&core, "utilities"), []);
    assert_eq!(ranked(&core, "term"), [hit("Terminal", Tier::NamePrefix)]);
}

fn app(name: &str, locator: &str) -> Item {
    Item {
        kind: Kind::App,
        name: name.to_string(),
        locator: locator.to_string(),
    }
}

#[test]
fn replacing_the_items_of_a_kind_forgets_the_old_ones_and_finds_the_new_ones() {
    let core = Core::new();
    core.replace(
        Kind::App,
        [
            app("Safari", "/Applications/Safari.app"),
            app("Notes", "/System/Applications/Notes.app"),
        ],
    );

    core.replace(
        Kind::App,
        [
            app("Notes", "/Applications/Notes.app"),
            app("Numbers", "/Applications/Numbers.app"),
        ],
    );

    assert_eq!(ranked(&core, "safari"), []);
    let notes = core.search("no", 50);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].name, "Notes");
    assert_eq!(notes[0].locator, "/Applications/Notes.app");
    assert_eq!(ranked(&core, "num"), [hit("Numbers", Tier::NamePrefix)]);
}

#[test]
fn replacing_the_items_of_a_kind_with_none_leaves_nothing_to_find() {
    let core = core_with_apps(&["Safari", "Notes"]);

    core.replace(Kind::App, []);

    assert_eq!(ranked(&core, "safari"), []);
    assert_eq!(ranked(&core, "notes"), []);
}

#[test]
fn items_added_after_a_replace_are_found_beside_the_replacements() {
    let core = Core::new();
    core.replace(Kind::App, [app("Notes", "/Applications/Notes.app")]);

    core.add(app("Notes Helper", "/Applications/Notes Helper.app"));

    assert_eq!(
        ranked(&core, "notes"),
        [
            hit("Notes", Tier::ExactName),
            hit("Notes Helper", Tier::NamePrefix),
        ]
    );
}

#[test]
fn a_core_answers_queries_from_several_threads_while_items_are_added() {
    let core = core_with_apps(&["Safari", "Notes"]);

    std::thread::scope(|scope| {
        let searchers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    for _ in 0..200 {
                        assert_eq!(ranked(&core, "safari"), [hit("Safari", Tier::ExactName)]);
                    }
                })
            })
            .collect();
        for n in 0..200 {
            core.add(app(&format!("Numbers {n}"), ""));
        }
        for searcher in searchers {
            searcher.join().unwrap();
        }
    });

    assert_eq!(core.search("numbers", usize::MAX).len(), 200);
}
