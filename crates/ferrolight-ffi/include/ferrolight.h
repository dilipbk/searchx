/*
 * The C-compatible boundary of the Ferrolight core (ADR 0004).
 *
 * Written by hand to match crates/ferrolight-ffi/src/lib.rs; a test in that
 * crate checks that each exported function and code is declared here.
 *
 * Text crosses as UTF-8 pointer and length pairs, never NUL-terminated. A null
 * pointer reads as empty text, whatever its length. Bytes that are not UTF-8 are
 * read with U+FFFD replacement characters, except in a path, which is refused
 * instead (replacing a byte would name another path). No call lets a failure
 * inside the core escape: a call that fails returns false, zero or null instead.
 *
 * Threads: the core keeps itself consistent, so any calls on one core may run
 * at the same time, from any threads, except ferrolight_core_free, which needs
 * the core to itself: the caller makes sure no other call on that core runs
 * meanwhile. A search or a status read waits at most for a short change to the
 * index, never for a reading of the folder; ferrolight_core_index_folder and
 * ferrolight_core_save_index can wait much longer (see each), so call them off
 * the thread that draws the interface. Results belong to whoever searched; each
 * Results handle is read by one thread at a time and stays valid, with all its
 * text, until it is freed, even after the core's Items are replaced or the core
 * itself is freed. A clipboard entry fetched whole is the same: it belongs to
 * whoever fetched it and stays valid until freed, even after the entry is
 * deleted or the history closed.
 */

#ifndef FERROLIGHT_H
#define FERROLIGHT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Kind codes: the category an Item belongs to. An app's locator is its bundle
 * path on macOS and its AppUserModelID on Windows; a file's or folder's is its
 * full path, starting with the indexed folder's path exactly as it was given.
 * A package, such as an app or a Photos library found in the indexed folder, is
 * a file.
 *
 * FERROLIGHT_KIND_ANSWER marks a Result that carries an answer instead of
 * pointing at an Item: an Instant Answer, or a recalled calculation (see
 * ferrolight_core_search). Its name is the text to show, its `copied` text is
 * what Return copies, its note is shown beside it, and its locator is the Query
 * it answers, which is what ferrolight_core_record_calculation is given back.
 *
 * An answer whose `copied` text is empty is a notice, with nothing to copy,
 * such as the one the Query `=` shows while the calculation history is empty:
 * it is shown like any answer row, with its note under its name, but cannot be
 * chosen. Return and a click on it do nothing, and it is never drawn in the
 * search field.
 *
 * FERROLIGHT_KIND_CLIPBOARD marks an entry of the clipboard history, listed by
 * the clipboard Scope (see ferrolight_core_search). Its name is the entry's
 * preview (see ferrolight_core_record_clipboard), its locator is empty, and it
 * carries its entry_id, copied_at_ms, source_app, content_kind and pinned.
 * One whose entry_id is 0 is a notice instead, such as "Clipboard history is
 * off": it is shown with its note under its name but cannot be chosen, pinned
 * or deleted.
 *
 * FERROLIGHT_KIND_SETTINGS marks a page of the system's settings, such as
 * Displays, which the interface lists and gives the core like the apps (see
 * ferrolight_core_replace_items); its locator is what the interface opens it
 * by. It is ranked, chosen and learned about like an app.
 *
 * FERROLIGHT_KIND_COMMAND marks a Command: an action the interface performs
 * when it is chosen, such as locking the screen. The interface lists the
 * Commands it can perform and gives them to the core like the apps (see
 * ferrolight_core_replace_items); its locator is what the interface knows it
 * by. It is ranked, chosen and learned about like an app, and no Scope lists
 * it.
 *
 * FERROLIGHT_KIND_WEB_SEARCH marks the row that offers to search the web for
 * the Query (see ferrolight_core_search). Its name is the Query, its lead the
 * words shown before it ("Search the web for"), its note the search engine
 * ("Google"), and its locator the address that searches for it, which the
 * interface opens in the default browser when it is chosen. Nothing is sent
 * before then. It points at no Item: it is never recorded as chosen.
 *
 * FERROLIGHT_KIND_SUGGESTION marks a Suggestion: text for the interface to
 * put in the search field, in place of the Query, when it is chosen; its
 * locator is that text and its name what to show: a past Query from the Query
 * History, which is `forgettable` (see ferrolight_core_forget).
 *
 * FERROLIGHT_KIND_SCOPE marks a Scope that fits what was typed, offered to be
 * entered (see ferrolight_core_search). Its name says what it lists, the same
 * label ferrolight_results_scope gives once it is entered ("Files"), and its
 * locator is the Query that enters it ("/file "), which the interface searches
 * for in place of the Query when the row is chosen or Tab is pressed.
 *
 * FERROLIGHT_KIND_QUICKLINK marks a Quicklink of the settings (see
 * ferrolight_core_search): a named address, opened in the default browser or in
 * the app it belongs to when it is chosen. Nothing is sent before then. Its note
 * is the site it goes to ("google.com"), or an app link's scheme ("obsidian:"),
 * after its Keyword while no words are typed for it ("g · google.com"). Its
 * words are the ones typed for it, to show after its name, and its locator is
 * the address with them filled in. While it waits for its words, its `fill` is
 * not empty: choosing it puts that text ("g ") in the search field in place of
 * the Query, the panel stays, and its locator, which still has `{query}` in it,
 * is not opened. One that is not `choosable` is a notice: there are none, and
 * its note says how to add one.
 *
 * FERROLIGHT_KIND_SNIPPET marks a Snippet of the settings: a text to paste into
 * the app the person was in when it is chosen, filled in with
 * ferrolight_core_fill_snippet. Its locator is its name, and its note the start
 * of its text on one line, to show after its Keyword. One that is not
 * `choosable` is a notice, as for a Quicklink.
 *
 * FERROLIGHT_KIND_WINDOW marks an open window, to bring to the front when it is
 * chosen. Its name is its title, its locator its app's, its note its app's name
 * and where it is ("Google Chrome · Minimized"), and its `window_id` what the
 * interface gave it. It is never recorded: ferrolight_core_record_pick refuses it.
 * One with a `window_id` of 0 is no window: when it is `choosable` it offers to ask
 * the person to let Ferrolight read the titles (see ferrolight_core_hide_windows),
 * and otherwise it is a notice that none is open.
 */
#define FERROLIGHT_KIND_APP 0u
#define FERROLIGHT_KIND_FILE 1u
#define FERROLIGHT_KIND_FOLDER 2u
#define FERROLIGHT_KIND_ANSWER 3u
#define FERROLIGHT_KIND_CLIPBOARD 4u
#define FERROLIGHT_KIND_SETTINGS 5u
#define FERROLIGHT_KIND_SUGGESTION 6u
#define FERROLIGHT_KIND_COMMAND 7u
#define FERROLIGHT_KIND_WEB_SEARCH 8u
#define FERROLIGHT_KIND_SCOPE 9u
#define FERROLIGHT_KIND_QUICKLINK 10u
#define FERROLIGHT_KIND_SNIPPET 11u
#define FERROLIGHT_KIND_WINDOW 12u

/*
 * Where an open window is (see ferrolight_core_set_windows): on the desktop in
 * sight, minimized, or on a desktop or in a full-screen space out of sight.
 */
#define FERROLIGHT_WINDOW_HERE 0u
#define FERROLIGHT_WINDOW_MINIMIZED 1u
#define FERROLIGHT_WINDOW_ON_ANOTHER_DESKTOP 2u

/*
 * Tier codes: how well an Item's name matches a Query, best (lowest) first.
 * Loose Results come back only when nothing matched in a better Tier. An answer
 * and a clipboard entry are matched by no name, so their Tier code is
 * FERROLIGHT_TIER_NONE.
 */
#define FERROLIGHT_TIER_EXACT_NAME 0u
#define FERROLIGHT_TIER_NAME_PREFIX 1u
#define FERROLIGHT_TIER_WORD_PREFIX 2u
#define FERROLIGHT_TIER_INITIALS 3u
#define FERROLIGHT_TIER_SUBSTRING 4u
#define FERROLIGHT_TIER_LOOSE 5u
#define FERROLIGHT_TIER_NONE 0xFFFFFFFFu

/*
 * What ferrolight_core_index_folder returns: indexing started; the root is not
 * UTF-8 text naming a folder that can be reached; or indexing could not start
 * for another reason (a null core, a data directory that is not UTF-8, or the
 * system refused).
 */
#define FERROLIGHT_INDEX_FOLDER_STARTED 0u
#define FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER 1u
#define FERROLIGHT_INDEX_FOLDER_COULD_NOT_START 2u

/*
 * Index state codes: what the file index is doing. Idle: no folder is indexed.
 * Scanning: the folder is being read, to build the index or to catch up with the
 * disk; a first reading adds each folder's files and folders as soon as that
 * folder is listed, so they are found and counted while it goes on.
 * Watching: the index is in line with the disk and follows changes as they
 * happen. Not watching: changes cannot be followed as they happen, so the whole
 * folder is read again every few minutes.
 */
#define FERROLIGHT_INDEX_STATE_IDLE 0u
#define FERROLIGHT_INDEX_STATE_SCANNING 1u
#define FERROLIGHT_INDEX_STATE_WATCHING 2u
#define FERROLIGHT_INDEX_STATE_NOT_WATCHING 3u

/* A core: the Items and everything that answers a Query over them. Opaque. */
typedef struct FerrolightCore FerrolightCore;

/* The Results of one search, owning their text. Opaque. */
typedef struct FerrolightResults FerrolightResults;

/* One Item handed to the core. The core copies the text during the call. */
typedef struct FerrolightItem {
    /* The name a Query is matched against. */
    const uint8_t *name;
    size_t name_len;
    /* Where the interface finds the Item to open it, such as an app's bundle path. */
    const uint8_t *locator;
    size_t locator_len;
} FerrolightItem;

/* One Result read back from the core. Its text is valid until its Results are freed. */
typedef struct FerrolightResult {
    /* An Item's name, or the text an answer shows. */
    const uint8_t *name;
    size_t name_len;
    /* Where the interface finds an Item; for an answer, the Query it answers. */
    const uint8_t *locator;
    size_t locator_len;
    /* A FERROLIGHT_KIND_ code. */
    uint32_t kind;
    /* A FERROLIGHT_TIER_ code; FERROLIGHT_TIER_NONE for an answer. */
    uint32_t tier;
    /* An answer's text to copy when it is chosen; empty for an Item. */
    const uint8_t *copied;
    size_t copied_len;
    /*
     * A short note shown beside an answer, such as the date of the exchange
     * rates or a time zone, or the second line of a Quicklink or a Snippet;
     * empty for every other Item and for an answer without one.
     */
    const uint8_t *note;
    size_t note_len;
    /*
     * The Keyword of an app, file, folder, settings page, Command or Snippet, to
     * start the line under its name with ("ps"); empty without one, and for every
     * other Result: a Quicklink's note has its own.
     */
    const uint8_t *keyword;
    size_t keyword_len;
    /*
     * Text shown before the name in a quieter style: for a recalled
     * calculation, its Query and an equals sign ("120 + 15% ="), so the name
     * is its answer alone; empty for everything else.
     */
    const uint8_t *lead;
    size_t lead_len;
    /*
     * The words typed for a Quicklink after its Keyword, as they were typed, to
     * show after its name in a quieter style; empty for every other Result, and
     * for a Quicklink without words. Never write them to a file or a log.
     */
    const uint8_t *words;
    size_t words_len;
    /*
     * What to put in the search field in place of the Query when it is chosen,
     * for a Quicklink that waits for its words ("g "); empty for one that opens
     * its locator, and for every other Result.
     */
    const uint8_t *fill;
    size_t fill_len;
    /*
     * A Quicklink's address as the settings have it, without any words, which
     * names it there (see ferrolight_core_change_quicklink); empty for every
     * other Result.
     */
    const uint8_t *saved_address;
    size_t saved_address_len;
    /*
     * A clipboard entry's id, which the clipboard calls take; 0 for a notice
     * and for every Result that is not a clipboard entry.
     */
    int64_t entry_id;
    /*
     * When a clipboard entry was last copied, in milliseconds since 1970-01-01
     * UTC, for the interface to show as "5 min ago"; 0 for every other Result.
     */
    int64_t copied_at_ms;
    /*
     * The name of the app a clipboard entry was copied from; empty when it is
     * not known and for every other Result.
     */
    const uint8_t *source_app;
    size_t source_app_len;
    /*
     * What a clipboard entry holds, a FERROLIGHT_CONTENT_ code;
     * FERROLIGHT_CONTENT_NONE for every other Result.
     */
    uint32_t content_kind;
    /*
     * What a clipboard entry is to a person, for the icon beside it, a
     * FERROLIGHT_ENTRY_ code; FERROLIGHT_ENTRY_NONE for every other Result.
     */
    uint32_t entry_type;
    /*
     * The colour a clipboard entry of type FERROLIGHT_ENTRY_COLOUR names, as
     * 0xRRGGBBAA; 0 for every other Result.
     */
    uint32_t colour;
    /*
     * Whether a clipboard entry has a picture of its own to show in place of
     * its type's icon: a copied image, one image file alone, or one app alone,
     * whose picture is its icon. False for every other Result.
     */
    bool has_picture;
    /* Whether a clipboard entry is pinned; false for every other Result. */
    bool pinned;
    /*
     * Whether what was learned put an app, file, folder, settings page, Command
     * or Quicklink where it is, so the interface can offer to forget it (see
     * ferrolight_core_forget): it was chosen for this very Query, so it is
     * first, or it is listed with nothing typed (or nothing after a Scope)
     * because it was opened before. Also true for a past Query offered as a
     * Suggestion. False for every other Result.
     */
    bool forgettable;
    /*
     * Whether choosing it does anything: true for every Result but a notice,
     * which is an answer with nothing to copy (what the Query `=` shows while
     * no calculation is kept), a clipboard Result without an entry (such as
     * "Clipboard history is off"), or a Quicklink or Snippet Result when there are none.
     */
    bool choosable;
    /*
     * Whether it is an Instant Answer that may be drawn in the search field
     * after the Query, when it fits there, instead of as a row. False for a
     * recalled calculation, whose Query is read before it in its row; for a
     * notice; for an answer converting money at an exchange rate more than a
     * week older than the others, whose note says so and is read in full in
     * its row; and for every Result that is not an answer.
     */
    bool may_show_in_field;
    /*
     * The id an open window was given to ferrolight_core_set_windows with; 0 for
     * every other Result, and for what their Scope says while it lists none.
     */
    uint64_t window_id;
} FerrolightResult;

/*
 * What the file index holds and what it is doing:
 * - files: file Items in the index, links and packages included;
 * - folders: folder Items in the index;
 * - unreadable_folders: folders whose contents could not be read, as last counted;
 * - non_unicode_names: names left out because they are not Unicode, as last counted;
 * - state: a FERROLIGHT_INDEX_STATE_ code;
 * - loaded_saved_index: whether the index started from a saved index.
 */
typedef struct FerrolightIndexStatus {
    uint64_t files;
    uint64_t folders;
    uint64_t unreadable_folders;
    uint64_t non_unicode_names;
    uint32_t state;
    bool loaded_saved_index;
} FerrolightIndexStatus;

/*
 * An open window, as ferrolight_core_set_windows takes it:
 * - id: what the interface knows it by while it is open; never 0;
 * - title: its title as its app gives it, empty without one: the core cuts the
 *   app's name from its end;
 * - app_name: its app's name; app: its app's locator, as the interface gives the
 *   app itself;
 * - place: a FERROLIGHT_WINDOW_ code.
 */
typedef struct FerrolightWindow {
    uint64_t id;
    const uint8_t *title;
    size_t title_len;
    const uint8_t *app_name;
    size_t app_name_len;
    const uint8_t *app;
    size_t app_len;
    uint32_t place;
} FerrolightWindow;

/* The version of this boundary: 30. Check it before making any other call. */
uint32_t ferrolight_abi_version(void);

/* Creates a core holding no Items. Null only if it could not be created. */
FerrolightCore *ferrolight_core_new(void);

/*
 * Frees a core. Null is ignored. Needs the core to itself. If it indexes a
 * folder, indexing stops first: a reading of the folder in progress is cut
 * short, and the index is saved if it changed and has a data directory.
 */
void ferrolight_core_free(FerrolightCore *core);

/*
 * Replaces every Item of the Kind with code `kind` by the `count` Items at
 * `items`; Items of other Kinds are kept. Returns false, changing nothing, if
 * `core` is null, the Kind code is not FERROLIGHT_KIND_APP,
 * FERROLIGHT_KIND_SETTINGS or FERROLIGHT_KIND_COMMAND, or `items` is null while
 * `count` is not zero: only apps, settings pages and Commands are given to the
 * core this way, and files and folders come from ferrolight_core_index_folder.
 */
bool ferrolight_core_replace_items(FerrolightCore *core, uint32_t kind, const FerrolightItem *items, size_t count);

/*
 * Replaces the open windows by the `count` at `windows`, front to back as the
 * system has them, with `current` the id of the one the person is in, or 0 when
 * they are in none. Call it each time the panel is shown, and when a window was
 * closed from it. That order is by use for the windows in sight and, if
 * `across_desktops`, for those on other desktops too, as on Windows. For the rest
 * the system does not say when each was last used, so the core keeps the place of
 * each it was given before. Windows are held in memory alone: nothing about one is
 * saved or learned. Returns false, changing
 * nothing, if `core` is null, `windows` is null while `count` is not zero, or a
 * window's id is 0 or its place none of the FERROLIGHT_WINDOW_ codes.
 */
bool ferrolight_core_set_windows(FerrolightCore *core, const FerrolightWindow *windows, size_t count, uint64_t current, bool across_desktops);

/*
 * Says that the system does not let Ferrolight read the open windows, as macOS
 * does not until the person allows it. Those held are forgotten, ordinary Queries
 * find none, and their Scope has one Result that offers to ask (see
 * FERROLIGHT_KIND_WINDOW). Ends with the next ferrolight_core_set_windows. Null is
 * ignored.
 */
void ferrolight_core_hide_windows(FerrolightCore *core);

/*
 * Searches for the Query of `query_len` bytes at `query`, returning at most
 * `limit` Results, best first. Returns null if `core` is null or the search
 * failed; otherwise free the Results with ferrolight_results_free.
 *
 * Apps, files and folders are ranked by how well their names match (their
 * Tier) and by what was learned from what was chosen (see
 * ferrolight_core_record_pick): the ones chosen for this very Query come
 * first, the one chosen last first; within a Tier, one chosen for a shorter
 * Query this one starts with comes first, then the ones opened before, by
 * Frecency; and once most Picks are of files and folders, they come before
 * apps within each Tier. One first because it was chosen for this very Query
 * is `forgettable`.
 *
 * With nothing typed (an empty or blank Query), the apps, files and folders
 * opened most are returned, best first, with no Tier (FERROLIGHT_TIER_NONE);
 * none until something was chosen. Each is `forgettable`.
 *
 * When the Query is calculable (a calculation, a conversion, a time in another
 * zone, a count of days), its Instant Answer is the first Result, of Kind
 * FERROLIGHT_KIND_ANSWER, ahead of every app, file and folder; it counts toward
 * `limit`. "Now" is read from the system clock in the system's time zone.
 *
 * Suggestions. Up to two past Queries from the Query History that start with
 * what was typed come right after the first Result, as Results of Kind
 * FERROLIGHT_KIND_SUGGESTION (the most used first, then the most recent); with
 * nothing else found they come first, before the offer to search the web
 * below. They count toward `limit`.
 *
 * Quicklinks (web.quicklinks in the settings, see ferrolight_settings_quicklink)
 * are found by their name and by their Keyword, whichever matches better, and
 * rank with settings pages and Commands. One whose Keyword is typed whole comes
 * first, below only an answer and what was chosen for this very Query: one whose
 * address has `{query}` in it once a space and at least one more character
 * follow ("g rust"), and one without at once ("standup"). What else the Query
 * finds stays below it, and no Correction is looked for.
 *
 * Snippets (see ferrolight_settings_snippet) are found by their name and by
 * their Keyword, and rank with settings pages and Commands. Their text is
 * looked through only within their own Scope, after the names.
 *
 * Searching the web. When a Query with something typed and no Scope finds no
 * app, file, folder, settings page, Command, Quicklink or Snippet and has no answer, the
 * last Result, after any Suggestions, is one of Kind FERROLIGHT_KIND_WEB_SEARCH
 * that offers to search the web for it with the search engine chosen in the
 * settings (web.search_engine, Google until another is chosen). It counts toward
 * `limit`. A Scope asks only for what is on this device, so it never offers one.
 *
 * Completion. ferrolight_results_completion gives the text that would finish
 * the Query as the first Result's name, when that Result is an app, file,
 * folder, settings page, Command, Quicklink or Snippet chosen before and its name starts
 * with what was typed (within a Scope, with the words after it); none after a
 * space. While one Scope alone is offered, it is the rest of its name instead.
 *
 * Correction. When a Query with no answer finds nothing better than a loose
 * match and was picked for nothing, the core may search for a spelling of it
 * with one word changed by an edit or two, taken from the names of apps,
 * settings pages, Commands, Quicklinks, Snippets (their Keywords too) and Items opened
 * before, and from past Queries; within a Scope, from its own Items, and never
 * in a Scope of files or folders or the clipboard. When that spelling finds an
 * app, settings page, Command, Quicklink, Snippet or Item opened before that matches
 * well, its Results are returned in place of the Query's, and
 * ferrolight_results_correction gives the spelling, for the interface to show
 * above them ("Showing results for calculator"); the search field keeps what was
 * typed. Choosing one of them is recorded with ferrolight_core_record_pick and
 * the typed Query as usual.
 *
 * Scopes. A Query that starts, after any spaces, with `/`, letters and a space
 * is narrowed to a Scope; the words after that space filter within it. Nobody
 * has to remember a Scope's exact name: each has a name and aliases, and the
 * letters choose the first, in the order below, that fits, ignoring case:
 * (1) they are exactly a Scope's name or an alias; or, when they are none,
 * (2) they begin one.
 *
 * Until that space nothing is narrowed: the Scopes that fit are offered, as
 * Results of Kind FERROLIGHT_KIND_SCOPE before every other, and the Query is
 * searched as an ordinary one after them. They are offered for `/` alone; for
 * `/` and letters that fit as above, or that only appear in order in a name,
 * which is a guess and stays an offer after a space too; and for a single word
 * without `/`, of three letters or more, that fits as above (`cli`), unless it
 * has an answer or is the whole Keyword of an Item, unless a Quicklink that takes words.
 * ferrolight_results_selected says which Result to select then. When nothing
 * fits, the Query is an ordinary one, so a path such as `/usr/local` is searched
 * as typed; no alias is a folder at the root of a Mac or Linux disk.
 *
 * The Scopes, by name, then aliases: `app` (`apps`) for apps; `file` (`files`)
 * for files and never folders; `folder` (`folders`, `dir`) for folders; `doc`
 * (`docs`, `documents`), `image` (`images`, `photos`, `pictures`), `video`
 * (`videos`, `movies`) and `audio` (`music`) for files of that type, told by
 * their extension in any case (the lists are in
 * crates/ferrolight-core/src/names.rs); `settings` (`prefs`) for settings pages;
 * `quicklink` (`quicklinks`, `ql`) for Quicklinks and `snippet` (`snippets`) for
 * Snippets, which each say how to add one while there are none; `window`
 * (`windows`) for the open windows; and `clipboard` (`clip`, `cb`) for the clipboard
 * history. Within any but the windows and the clipboard, Results are ranked as without a Scope,
 * among the Items of the Scope alone, with no answers; with nothing after the
 * Scope, its Items are listed: the ones opened most first, then apps, settings
 * pages, Quicklinks and Snippets alphabetically, files and folders the most recently
 * changed first. No Scope lists Commands.
 *
 * The clipboard Scope returns the clipboard entries whose text, file paths or
 * source app's name hold every filtering word (ignoring case and accents)
 * instead of answers, apps, files and folders, as Results of Kind
 * FERROLIGHT_KIND_CLIPBOARD: pinned entries first, then the others, each newest
 * first, at most `limit`. Ordinary Queries never list clipboard entries.
 *
 * Open windows. The window Scope returns the windows last given to
 * ferrolight_core_set_windows whose title and app's name match the words, as
 * Results of Kind FERROLIGHT_KIND_WINDOW, best first and however many there are,
 * whatever `limit` is; with nothing after the Scope, all of them, the most recently
 * used first and the one the person is in last, so the first is the one they were in
 * before. An ordinary Query finds up to three
 * by their titles alone, while windows.show_in_search is true, never the one the
 * person is in: each after the apps, settings pages, Commands, Quicklinks and
 * Snippets that lead the files, and before the files and folders that match as
 * well.
 */
FerrolightResults *ferrolight_core_search(const FerrolightCore *core, const uint8_t *query, size_t query_len, size_t limit);

/* The number of Results; zero for null. */
size_t ferrolight_results_count(const FerrolightResults *results);

/*
 * Writes Result `index` (0 is the best) to `out` and returns true. Returns false,
 * writing nothing, if `results` or `out` is null or `index` is not below the count.
 */
bool ferrolight_results_get(const FerrolightResults *results, size_t index, FerrolightResult *out);

/*
 * The Completion of the Query the Results were found for (see
 * ferrolight_core_search): the text that would finish it as the first
 * Result's name, valid until the Results are freed. Writes its length to `len`
 * unless `len` is null. Returns null, with a length of 0, when there is none
 * or `results` is null.
 */
const uint8_t *ferrolight_results_completion(const FerrolightResults *results, size_t *len);

/*
 * The Correction the Query the Results were found for was searched for as, in
 * its place (see ferrolight_core_search): the corrected Query, folded, valid
 * until the Results are freed. Writes its length to `len` unless `len` is
 * null. Returns null, with a length of 0, when there is none or `results` is
 * null.
 */
const uint8_t *ferrolight_results_correction(const FerrolightResults *results, size_t *len);

/*
 * The Scope the Query the Results were found for is narrowed to (see
 * ferrolight_core_search), for the interface to show as chosen: its label,
 * such as "Files" or "Clipboard history", valid for as long as the program
 * runs. Writes the label's length to `len` and, to `words_start`, the byte
 * offset in the Query where the words after the Scope start (after the
 * spaces that end its name), unless either is null. Returns null, writing 0 to
 * both, when the Query is narrowed to no Scope, also while one is only offered,
 * or `results` is null.
 */
const uint8_t *ferrolight_results_scope(const FerrolightResults *results, size_t *len, size_t *words_start);

/*
 * The position of the Result to select first when something is typed: 0, or
 * the first after the Scopes offered when it matches well or was chosen for
 * this Query, so that Return on "photos" still opens the app of that name.
 * Zero for null or no Results.
 */
size_t ferrolight_results_selected(const FerrolightResults *results);

/* Frees Results and their text. Null is ignored. */
void ferrolight_results_free(FerrolightResults *results);

/*
 * What is learned from what is chosen, kept only on the device: each Pick (an
 * app, file or folder chosen for a Query), each Item's Frecency (how often and
 * how recently it was opened, halving every 30 days without use) and so
 * Affinity (whether most Picks are of files and folders). It is kept in the
 * data directory (see ferrolight_core_set_data_directory), in a plain-text
 * file of its own, `learned.txt`; until one is set it is used but not kept. At
 * most 1,000 Items and 1,000 Picks are kept: past that the least used Items and
 * the Picks chosen longest ago are forgotten, and an Item unused for about 100
 * days fades out with its Picks. Each of these calls is quick, and saving
 * writes one small file without waiting for the disk.
 */

/*
 * Records that the app, file, folder, settings page, Command, Quicklink or
 * Snippet of Kind code `kind` (FERROLIGHT_KIND_APP, _FILE, _FOLDER, _SETTINGS,
 * _COMMAND, _QUICKLINK or _SNIPPET) at the locator of `locator_len` bytes at `locator`, as a Result
 * gave it, was chosen now for the Query of `query_len` bytes at `query`: call it
 * when the person opens a Result, with the Query they had typed. It counts
 * toward the Item's Frecency, and is a Pick for the Query unless the Query is
 * empty or blank; the Query is recorded in the Query History too. The Query is
 * folded as for a search, so the Pick counts for it however it is written. For a
 * Quicklink opened with words, only its Frecency grows: neither the words nor
 * the Query they are in is kept anywhere. Call it too when one that waits for
 * its words is chosen. Returns true once recorded and saved; false, recording
 * nothing, if `core` is null, the Kind code is not one of those seven, the locator
 * is empty, or no Quicklink gives that locator for that Query; false too if what
 * is learned could not be saved, though it is still used until the core is
 * freed.
 */
bool ferrolight_core_record_pick(FerrolightCore *core, const uint8_t *query, size_t query_len, uint32_t kind, const uint8_t *locator, size_t locator_len);

/*
 * Forgets what put the Result of Kind code `kind` at `locator` where it is among
 * the Results for the Query of `query_len` bytes at `query`: call it for a
 * Result whose `forgettable` is true, with the Query it was found for. For an
 * app, file, folder, settings page, Command, Quicklink or Snippet and a Query, it forgets
 * the Item's Pick for that Query, so it goes back to where it matches; the
 * Frecency the Pick added stays. With nothing typed (an empty or blank Query, or
 * a Scope with nothing after it), it forgets everything learned about the Item,
 * its Frecency and every Pick of it, so it is no longer listed first then. For a
 * Suggestion (FERROLIGHT_KIND_SUGGESTION), it forgets the past Query at
 * `locator` from the Query History. Returns true once forgotten and saved; false
 * if there was nothing to forget, `core` is null, the Kind code is none of
 * those, or the change could not be saved (it still holds until the core is
 * freed).
 */
bool ferrolight_core_forget(FerrolightCore *core, const uint8_t *query, size_t query_len, uint32_t kind, const uint8_t *locator, size_t locator_len);

/*
 * Forgets everything learned from what was chosen: every Pick, every Item's
 * Frecency and so Affinity, so Results are ranked as on the first day. Returns
 * true once forgotten and saved, also when nothing was learned; false if `core`
 * is null or the file could not be written (it is still all forgotten until
 * the core is freed).
 */
bool ferrolight_core_forget_learned(FerrolightCore *core);

/*
 * The Query History: the Queries a Result was chosen for (an Item opened, see
 * ferrolight_core_record_pick, or an answer copied, see
 * ferrolight_core_record_calculation), kept only on the device in
 * `queries.txt` in the data directory, and offered back as Suggestions. Each is
 * kept once, however it was written, as last typed, with a fading score of how
 * often and how recently it was chosen. At most 500 are kept; past that the
 * least used are forgotten, and one unused for about 100 days fades out by
 * itself. One entry is forgotten with ferrolight_core_forget.
 */

/*
 * Forgets every Query in the Query History. Returns true once saved; false if
 * `core` is null or the file could not be written.
 */
bool ferrolight_core_clear_query_history(FerrolightCore *core);

/*
 * Pauses recording Queries (`paused` true), or takes it up again. While
 * paused, Queries recorded before are still suggested. The choice is kept with
 * the history. Returns true once saved; false if `core` is null or the file
 * could not be written (the choice holds until the core is freed).
 */
bool ferrolight_core_set_query_history_paused(FerrolightCore *core, bool paused);

/* Whether recording Queries is paused; false for null. */
bool ferrolight_core_query_history_paused(const FerrolightCore *core);

/*
 * Starts indexing the folder at `root` (UTF-8, `root_len` bytes): every file and
 * folder in it is found by name, and the index follows changes on disk until the
 * core is freed or another folder is indexed. Files and folders indexed before
 * are forgotten. What is skipped (the contents of dependency, build and cache
 * folders, of dot folders and of packages; dotfiles found only by a Query that
 * starts with a dot) is decided by the core. On Windows, files marked Hidden or
 * System are left out; folders marked so, and AppData, are found but their
 * contents are skipped; and so are a cloud folder's whose listing is not on the
 * computer yet. Nothing is ever opened, so no cloud file is downloaded.
 *
 * `data_dir` (UTF-8, `data_dir_len` bytes) is where the index is saved: now and
 * then while it changes, when indexing stops, and on ferrolight_core_save_index.
 * A saved index of the same folder found there is loaded before this returns,
 * so it can be searched at once. Null or empty means the index is never saved.
 *
 * Everything else happens in the background; ferrolight_core_index_status says
 * what. Returns a FERROLIGHT_INDEX_FOLDER_ code. May wait: for the saved index
 * to load, and for indexing of a folder indexed before to stop (see
 * ferrolight_core_free).
 */
uint32_t ferrolight_core_index_folder(FerrolightCore *core, const uint8_t *root, size_t root_len, const uint8_t *data_dir, size_t data_dir_len);

/*
 * Starts indexing the folders the settings name, as ferrolight_core_index_folder
 * indexes one: each folder in files.indexed_folders, leaving out each folder or
 * file in files.excluded_folders and everything inside it, with `~` standing
 * for the folder at `home` (UTF-8, `home_len` bytes), the person's home folder.
 * A folder that cannot be reached, such as a drive that is not connected, is
 * skipped; one inside another is indexed with it, once. Each is found by its
 * own name too, but for the home folder. From then on, whenever
 * those settings change (through ferrolight_core_set_setting_list, a reload or
 * a reset), the folders are indexed again at once, keeping what the saved index
 * in `data_dir` holds of them, until ferrolight_core_index_folder indexes a
 * folder by hand.
 *
 * Returns FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER if `home` is not a folder or no
 * folder the settings name can be indexed, and otherwise a code as
 * ferrolight_core_index_folder does. Uses the settings read from the data
 * directory set with ferrolight_core_set_data_directory, or the defaults (the
 * whole home folder) if none is set. May wait as ferrolight_core_index_folder
 * does.
 */
uint32_t ferrolight_core_index_folders(FerrolightCore *core, const uint8_t *home, size_t home_len, const uint8_t *data_dir, size_t data_dir_len);

/*
 * Saves the file index to the data directory now, and returns true once it is
 * written. Returns false if `core` is null, no folder is indexed, it was indexed
 * without a data directory, or the file could not be written. Waits while the
 * whole folder is being read, which for a first reading of a large folder can
 * take minutes.
 */
bool ferrolight_core_save_index(FerrolightCore *core);

/*
 * Writes the file index's status to `out` and returns true. Returns false,
 * writing nothing, if `core` or `out` is null. Quick enough to call often.
 */
bool ferrolight_core_index_status(const FerrolightCore *core, FerrolightIndexStatus *out);

/*
 * The core keeps four small files of its own in a data directory: the
 * exchange rates last downloaded and the calculation history, for Instant
 * Answers, what was learned from what was chosen, and the Query History. Until
 * one is set, no exchange rates are kept, so currency conversions have no
 * answer, no calculation is recorded, and what is learned and the Queries
 * recorded are used but forgotten when the core is freed; everything else is
 * answered all the same.
 */

/*
 * Keeps the exchange rates, the calculation history, what is learned and the
 * Query History in the folder at `data_dir` (UTF-8, `data_dir_len` bytes),
 * created when first written, and loads what is saved there now, in place of
 * anything learned or recorded so far. Also reads the settings file there
 * (see "Settings" below), writing one that gives every setting its default
 * if there is none, and applies it. Returns false, changing nothing, if
 * `core` is null or `data_dir` is empty or not UTF-8. Reads five small files,
 * so it is quick; it is separate from the file index's data directory, which
 * ferrolight_core_index_folder is given.
 */
bool ferrolight_core_set_data_directory(FerrolightCore *core, const uint8_t *data_dir, size_t data_dir_len);

/*
 * Sets the region the computer is set to, from the operating system's own
 * setting: an ISO 3166 code of two ASCII letters in any case (UTF-8,
 * `region_len` bytes), such as "NP" from Locale.current.region on macOS.
 * Currencies are understood however people write them, and a name several
 * currencies share ("rupees", "rs", "dollars", "$", "pesos", "¥") then means
 * the one used there: "100 rs to usd" is read in Nepalese rupees in Nepal and
 * in Indian rupees in India. With no region, or in one that uses none of
 * them, it means a fixed default, listed with every such name in
 * crates/ferrolight-answers/src/currency_names.rs; the answer always names
 * its currency by its ISO code. Empty clears the region. Returns false,
 * changing nothing, if `core` is null or `region` is neither empty nor two
 * ASCII letters (such as "419", a region made of several countries). Quick;
 * every search that starts after uses it.
 */
bool ferrolight_core_set_region(FerrolightCore *core, const uint8_t *region, size_t region_len);

/*
 * The exchange rates are downloaded once a day; the only other request is
 * "Check for updates", made only when the person chooses it (see
 * ferrolight_read_latest_release). The core decides when the rates are due and
 * reads what comes back; the app does the request:
 *
 * 1. Now and then (at launch, then about once an hour), the app asks
 *    ferrolight_core_exchange_rates_due, which is false while the setting
 *    privacy.download_exchange_rates is off.
 * 2. If it says yes, the app sends a plain GET to ferrolight_exchange_rates_url,
 *    with no cookies, no identifiers and nothing about the person.
 * 3. On a 200 response, it hands the body to
 *    ferrolight_core_accept_exchange_rates. Any failure is retried at the next
 *    check, an hour later.
 */

/*
 * Returns the URL to download the exchange rates from, as UTF-8 text that is
 * never freed, and writes its length to `len` unless it is null. It is every
 * currency's rate against the euro, from central banks and other official
 * sources, blended by Frankfurter (frankfurter.dev). Each currency keeps its own
 * date; crypto assets and precious metals in the response are left out.
 */
const uint8_t *ferrolight_exchange_rates_url(size_t *len);

/*
 * Whether the app should download the exchange rates now: a data directory is
 * set, the settings allow the download, and it holds none, or the ones it holds
 * were downloaded more than 24 hours before now by the system clock (or more
 * than 24 hours after it, so a clock that was wrong is not waited out). False
 * if `core` is null. Quick.
 */
bool ferrolight_core_exchange_rates_due(const FerrolightCore *core);

/*
 * Hands the core the body of a response from ferrolight_exchange_rates_url
 * (`response_len` bytes at `response`), downloaded just now. Returns true once
 * the rates are read, saved in the data directory and used for every search
 * that starts after. Returns false, keeping the rates held before, if `core` or
 * `response` is null, no data directory is set, the bytes are not exchange
 * rates from that source, or they could not be saved. Writes a file, so call it
 * off the thread that draws the interface; searches meanwhile do not wait for it.
 */
bool ferrolight_core_accept_exchange_rates(FerrolightCore *core, const uint8_t *response, size_t response_len);

/*
 * "Check for updates" (ADR 0006). The app asks GitHub only when the person
 * chooses "Check for Updates…", never on its own; the core decides what the
 * answer means:
 *
 * 1. The app sends a plain GET to ferrolight_latest_release_url, with no
 *    account, no token, no cookies and nothing about the person, following
 *    redirects (GitHub redirects a renamed repository's address).
 * 2. It hands the HTTP status and body of whatever answered, even an error, to
 *    ferrolight_read_latest_release with the running build's version, or
 *    status 0 and no body when nothing answered (offline, timed out, no
 *    secure connection).
 * 3. It shows what ferrolight_release_check_outcome says, and opens a newer
 *    release's page in the browser if the person asks. Nothing is downloaded
 *    or installed.
 */

/* What ferrolight_release_check_outcome reports: nothing newer than this build is published. */
#define FERROLIGHT_RELEASE_UP_TO_DATE 0u
/* A newer release is published: its version and page are given. */
#define FERROLIGHT_RELEASE_NEWER 1u
/* The repository has published no release yet. */
#define FERROLIGHT_RELEASE_NO_RELEASE_YET 2u
/* Nothing answered: the computer is offline or GitHub could not be reached. */
#define FERROLIGHT_RELEASE_UNREACHABLE 3u
/* GitHub's limit on checks from one address was reached. */
#define FERROLIGHT_RELEASE_RATE_LIMITED 4u
/* GitHub answered with an error instead of the release. */
#define FERROLIGHT_RELEASE_REFUSED 5u
/* GitHub's answer was not a release that can be read. */
#define FERROLIGHT_RELEASE_UNREADABLE 6u

/*
 * Returns the address to ask for the latest release, as UTF-8 text that is
 * never freed, and writes its length to `len` unless it is null. It is
 * GitHub's REST API for the latest release of Ferrolight's repository.
 */
const uint8_t *ferrolight_latest_release_url(size_t *len);

/*
 * Returns the core's own version, which is the workspace's version in
 * Cargo.toml, as UTF-8 text that is never freed, and writes its length to
 * `len` unless it is null. An app with no version of its own (one run from
 * its build folder rather than a bundle) reports this one.
 */
const uint8_t *ferrolight_version(size_t *len);

/* What checking for updates found, owning its text; freed by ferrolight_release_check_free. */
typedef struct FerrolightReleaseCheck FerrolightReleaseCheck;

/*
 * What checking for updates found, written by ferrolight_release_check_outcome.
 * The text stays valid until its check is freed; empty text is a null pointer
 * with length 0.
 */
typedef struct FerrolightReleaseOutcome {
    /* A newer release's version, or, when up to date, the latest release's (empty for a draft or pre-release); empty otherwise. */
    const uint8_t *version;
    size_t version_len;
    /* A newer release's page on GitHub (https://github.com/...), to open in the browser; empty otherwise. */
    const uint8_t *page;
    size_t page_len;
    /* Why the check could not be made, in a sentence a person can act on; empty when it was made. */
    const uint8_t *reason;
    size_t reason_len;
    /* A FERROLIGHT_RELEASE_ code. */
    uint32_t outcome;
} FerrolightReleaseOutcome;

/*
 * Decides what checking for updates found, from GitHub's answer to
 * ferrolight_latest_release_url: its HTTP `status` (0 when nothing answered)
 * and the `response_len` bytes of its body at `response`, for the running
 * build, whose version is the `current_len` bytes at `current` (such as
 * "0.2.0" or "v0.2.0"). A release is offered only if it is published, is not
 * a pre-release and is newer than `current`; a `current` that cannot be read
 * as a version is offered any release. 404 means no release yet; an answer that
 * is not a release with a readable tag and a page on github.com is unreadable.
 * Quick; needs no core. Returns null only if the core failed.
 */
FerrolightReleaseCheck *ferrolight_read_latest_release(uint32_t status, const uint8_t *response, size_t response_len, const uint8_t *current, size_t current_len);

/* Writes what `check` found to `out`. Returns false, writing nothing, if either is null. */
bool ferrolight_release_check_outcome(const FerrolightReleaseCheck *check, FerrolightReleaseOutcome *out);

/* Frees a check; does nothing for null. */
void ferrolight_release_check_free(FerrolightReleaseCheck *check);

/*
 * The Preview (ADR 0012): what the panel shows beside the Results of the
 * selected app, file or folder. The core decides what is shown and reads the
 * text; the interface asks the operating system for pictures and icons, and
 * draws. The interface keeps none of it once the panel hides.
 */

/* What ferrolight_preview_contents reports: its icon. The operating system must not be asked for a picture, as that could download the file or reach another computer. */
#define FERROLIGHT_PREVIEW_ICON 0u
/* The first lines of the file, as written. */
#define FERROLIGHT_PREVIEW_TEXT 1u
/* The picture the operating system makes of it, or its icon if it has none. */
#define FERROLIGHT_PREVIEW_PICTURE 2u

/* What the Preview of one app, file or folder shows, owning its text; freed by ferrolight_preview_free. */
typedef struct FerrolightPreview FerrolightPreview;

/*
 * What a Preview shows, written by ferrolight_preview_contents. The text stays
 * valid until its Preview is freed.
 */
typedef struct FerrolightPreviewContents {
    /* The first lines of a file that shows its text; null with length 0 otherwise. */
    const uint8_t *text;
    size_t text_len;
    /* The file's size in bytes; 0 without one. */
    uint64_t size;
    /* When it last changed, in seconds since 1970; 0 when not known. */
    int64_t modified;
    /* A FERROLIGHT_PREVIEW_ code. */
    uint32_t shows;
    /* Whether it has a size: a folder, and a package shown as one file, have none. */
    bool has_size;
    /* Whether `modified` is known. */
    bool has_modified;
    /* Whether it is no longer there; false when that is not known, as on another computer. */
    bool is_gone;
} FerrolightPreviewContents;

/*
 * Reads what the Preview of the app, file or folder at the `path_len` bytes of
 * UTF-8 at `path` shows. At most 16 KB of a file are read, a link is not
 * followed, a file that is not downloaded is never opened, and on Windows no
 * other computer is reached. A path that is missing or not UTF-8 gets an icon
 * and no details. Reads the disk, which can take long on a slow one, so call it
 * off the main thread; needs no core.
 * Returns null only if the core failed.
 */
FerrolightPreview *ferrolight_read_preview(const uint8_t *path, size_t path_len);

/* Writes what `preview` shows to `out`. Returns false, writing nothing, if either is null. */
bool ferrolight_preview_contents(const FerrolightPreview *preview, FerrolightPreviewContents *out);

/* Frees a Preview; does nothing for null. */
void ferrolight_preview_free(FerrolightPreview *preview);

/* What a part of a text drawn in the colours of code is (ADR 0018). */
#define FERROLIGHT_CODE_COMMENT 0u
#define FERROLIGHT_CODE_STRING 1u
#define FERROLIGHT_CODE_NUMBER 2u
#define FERROLIGHT_CODE_KEYWORD 3u

/* The parts of one text that are drawn in the colours of code; freed by ferrolight_code_free. */
typedef struct FerrolightCode FerrolightCode;

/* A part of a text drawn in one of the colours of code. */
typedef struct FerrolightCodePart {
    /* Where it starts in the text, in UTF-16 units. */
    uint32_t start;
    /* How long it is, in UTF-16 units; never 0. */
    uint32_t length;
    /* A FERROLIGHT_CODE_ code. */
    uint32_t kind;
} FerrolightCodePart;

/*
 * Finds the parts of the `text_len` bytes of UTF-8 at `text` that are drawn in
 * the colours of code: its comments, strings, numbers and keywords. `file_name`
 * is the name of the file it was read from, with or without its folder, which
 * says what language it is in; a file whose name does not say it is code has no
 * parts. It is null for code that was copied. Can take milliseconds for a long
 * text, so call it off the main thread; needs no core.
 * Returns null only if the core failed.
 */
FerrolightCode *ferrolight_read_code(const uint8_t *text, size_t text_len,
                                     const uint8_t *file_name, size_t file_name_len);

/*
 * The parts of `code`, in order and none over another, valid until it is freed,
 * with how many there are written to `count` unless it is null. Null, with 0
 * written to `count`, if `code` is null or has none.
 */
const FerrolightCodePart *ferrolight_code_parts(const FerrolightCode *code, size_t *count);

/* Frees the parts of a text; does nothing for null. */
void ferrolight_code_free(FerrolightCode *code);

/* Whether the Preview is on, as it was last left; off at first, and false for a null `core`. */
bool ferrolight_core_show_preview(const FerrolightCore *core);

/*
 * Turns the Preview on or off and saves it as general.show_preview. If the
 * settings file cannot be written, the choice holds until `core` is freed, and
 * no refusal is recorded. Writes one small file. Returns false only for a null
 * `core`.
 */
bool ferrolight_core_set_show_preview(FerrolightCore *core, bool on);

/*
 * The Tips (ADR 0013): one short line about something Ferrolight can do, shown
 * in the Preview while no Result is selected, with Flick holding up a sign for
 * it. The core holds the Tips, their order and the keys each names on the
 * operating system it is built for (macOS', or Windows', which Linux shares);
 * the interface draws Flick and its sign, runs the timer and asks for the next.
 */

/* What Flick holds up, written by ferrolight_core_next_tip: no sign, as Flick sleeps. */
#define FERROLIGHT_TIP_SIGN_NONE 0u
/* A `/`. */
#define FERROLIGHT_TIP_SIGN_SLASH 1u
/* A `=`. */
#define FERROLIGHT_TIP_SIGN_EQUALS 2u
/* A `%`. */
#define FERROLIGHT_TIP_SIGN_PERCENT 3u
/* A coin, `$`. */
#define FERROLIGHT_TIP_SIGN_COIN 4u
/* A clock. */
#define FERROLIGHT_TIP_SIGN_CLOCK 5u
/* The initials `vsc`. */
#define FERROLIGHT_TIP_SIGN_INITIALS 6u
/* A menu. */
#define FERROLIGHT_TIP_SIGN_MENU 7u
/* The number `1`. */
#define FERROLIGHT_TIP_SIGN_NUMBER 8u
/* A clipboard. */
#define FERROLIGHT_TIP_SIGN_CLIPBOARD 9u
/* A star, and Flick beams. */
#define FERROLIGHT_TIP_SIGN_STAR 10u
/* A `Tab` key. */
#define FERROLIGHT_TIP_SIGN_TAB 11u
/* An eye. */
#define FERROLIGHT_TIP_SIGN_EYE 12u
/* The Keyword `g`, and a space. */
#define FERROLIGHT_TIP_SIGN_KEYWORD 13u
/* Keys of an Item's own. */
#define FERROLIGHT_TIP_SIGN_HOTKEY 14u
/* Lines of text, and a text cursor. */
#define FERROLIGHT_TIP_SIGN_SNIPPET 15u
/* A window. */
#define FERROLIGHT_TIP_SIGN_WINDOW 16u

/*
 * A Tip, written by ferrolight_core_next_tip. Its text is never freed: it lasts
 * as long as the library is loaded.
 */
typedef struct FerrolightTip {
    const uint8_t *title;
    size_t title_len;
    /* One or two sentences. */
    const uint8_t *text;
    size_t text_len;
    /* A FERROLIGHT_TIP_SIGN_ code. */
    uint32_t sign;
} FerrolightTip;

/*
 * Writes the Tip after the last one this `core` gave to `out`, in a fixed order
 * that wraps round; the first is the first of the order. Leaves out the
 * clipboard Tip while clipboard.keep_history is not true, the money Tip while
 * privacy.download_exchange_rates is false, and the Quicklink Tip while no
 * Quicklink searches Google by the Keyword `g`, as the settings are at the
 * call. Which was last is kept only until `core` is freed, never in the
 * settings file. Quick, and reads no file. Returns false, writing nothing and
 * moving nothing on, if either is null.
 */
bool ferrolight_core_next_tip(FerrolightCore *core, FerrolightTip *out);

/*
 * The calculation history: each calculation whose answer the person copied,
 * newest first, at most 100. A Query of `=` alone (spaces around it ignored)
 * recalls it: ferrolight_core_search then returns the history, newest first, as
 * Results of Kind FERROLIGHT_KIND_ANSWER whose name is the answer, led by
 * "Query =" in their lead, copying the answer, with the Query as the locator;
 * it finds no Items. While no calculation is kept (or no data directory is
 * set), `=` returns one notice instead (see FERROLIGHT_KIND_ANSWER): its name
 * "No calculations yet", its note "Press Return on an answer to keep it here"
 * ("Enter" in place of "Return" outside macOS, as the key is named there),
 * nothing to copy, and `=` as its locator. The history is kept in the data
 * directory, in a plain file holding only the Queries and answers.
 */

/*
 * Records that the answer of `answer_len` bytes at `answer` was copied for the
 * calculation of `query_len` bytes at `query`: call it when the person chooses
 * an answer Result, with its locator and its copied text. It becomes the newest;
 * the same Query with the same answer recorded before moves to the top instead
 * of being kept twice, and the oldest past 100 is forgotten. The Query is kept
 * without the spaces around it, and recorded in the Query History too (unless
 * that is paused). Returns true once recorded and saved; false,
 * changing nothing, if `core` is null, no data directory is set, the Query or
 * the answer is blank or longer than 4096 bytes, or the history could not be
 * saved. Writes a small file without waiting for the disk.
 */
bool ferrolight_core_record_calculation(FerrolightCore *core, const uint8_t *query, size_t query_len, const uint8_t *answer, size_t answer_len);

/*
 * Forgets every recorded calculation, in memory and in the data directory.
 * Returns true once forgotten, also when there was nothing to forget; false if
 * `core` is null or the history could not be written.
 */
bool ferrolight_core_clear_calculations(FerrolightCore *core);

/*
 * The clipboard history: what the person copied, kept encrypted in one
 * database file in a data directory, with a 32-byte key the app keeps in the
 * operating system's keychain. The app reads the clipboard and the app it was
 * copied from and records each change; the core keeps, refuses, lists, pins,
 * deletes and forgets (ADR 0004). The store is open while the person keeps a
 * history and closed while it is off; nothing is recorded or listed while it
 * is closed. Every call on it may run at the same time as any other call; one
 * that writes the database (opening, recording, pinning, deleting, clearing,
 * pausing, changing how long entries are kept) can take a few milliseconds,
 * longer for a large image, and a clipboard Scope search meanwhile waits for it,
 * so call those off the thread that draws the interface.
 */

/* What ferrolight_core_open_clipboard returns. */
#define FERROLIGHT_OPEN_CLIPBOARD_OPENED 0u
/* The history in the directory was made with another key. Nothing was changed. */
#define FERROLIGHT_OPEN_CLIPBOARD_WRONG_KEY 1u
/* The directory holds files that are not a history this version can read. Nothing was changed. */
#define FERROLIGHT_OPEN_CLIPBOARD_DAMAGED 2u
/* A null core, a key that is not 32 bytes, a data directory that is empty or not UTF-8, or one that could not be read or written. */
#define FERROLIGHT_OPEN_CLIPBOARD_FAILED 3u

/* What ferrolight_core_record_clipboard returns: it is the newest entry now. */
#define FERROLIGHT_RECORD_CLIPBOARD_ADDED 0u
/* The same content was kept already: that entry is the newest now, with the new time. */
#define FERROLIGHT_RECORD_CLIPBOARD_MOVED_TO_TOP 1u
/* Not kept: marked as concealed, as password managers mark passwords. */
#define FERROLIGHT_RECORD_CLIPBOARD_CONCEALED 2u
/* Not kept: marked as transient, to be pasted once and not remembered. */
#define FERROLIGHT_RECORD_CLIPBOARD_TRANSIENT 3u
/* Not kept: recording is paused. */
#define FERROLIGHT_RECORD_CLIPBOARD_PAUSED 4u
/* Not kept: it holds no text, no image bytes and no files. */
#define FERROLIGHT_RECORD_CLIPBOARD_EMPTY 5u
/* Not kept: text over 1 MiB, or an image over 20 MiB. */
#define FERROLIGHT_RECORD_CLIPBOARD_TOO_LARGE 6u
/* Not kept: the pinned entries alone leave no room within 5,000 entries and 1 GiB. */
#define FERROLIGHT_RECORD_CLIPBOARD_FULL 7u
/* Not kept: no history is open, as while the person keeps none. */
#define FERROLIGHT_RECORD_CLIPBOARD_OFF 8u
/*
 * Not kept: a null core or copy, a content or image format code that is not
 * known, a path that is not UTF-8, a time the system cannot hold, or the
 * database could not be written.
 */
#define FERROLIGHT_RECORD_CLIPBOARD_FAILED 9u

/* Content codes: what a clipboard entry holds. None for every other Result. */
#define FERROLIGHT_CONTENT_NONE 0u
#define FERROLIGHT_CONTENT_TEXT 1u
#define FERROLIGHT_CONTENT_RICH_TEXT 2u
#define FERROLIGHT_CONTENT_IMAGE 3u
#define FERROLIGHT_CONTENT_FILES 4u

/*
 * Entry type codes: what a clipboard entry is to a person. Text is a link, an
 * email address or a colour when it holds one and nothing else, and code when
 * it looks like code, which is a guess. Files are what they all are: a folder,
 * an app, or what their names say; FILE when that is nothing below or differs.
 * None for every other Result.
 */
#define FERROLIGHT_ENTRY_NONE 0u
#define FERROLIGHT_ENTRY_TEXT 1u
#define FERROLIGHT_ENTRY_LINK 2u
#define FERROLIGHT_ENTRY_EMAIL 3u
#define FERROLIGHT_ENTRY_COLOUR 4u
#define FERROLIGHT_ENTRY_CODE 5u
#define FERROLIGHT_ENTRY_IMAGE 6u
#define FERROLIGHT_ENTRY_VIDEO 7u
#define FERROLIGHT_ENTRY_AUDIO 8u
#define FERROLIGHT_ENTRY_DOCUMENT 9u
#define FERROLIGHT_ENTRY_FOLDER 10u
#define FERROLIGHT_ENTRY_ARCHIVE 11u
#define FERROLIGHT_ENTRY_APP 12u
#define FERROLIGHT_ENTRY_FILE 13u

/* Ways of writing a colour, for ferrolight_write_colour: "#F5A524", "rgb(245 165 36)", "hsl(37 91% 55%)" and "oklch(78.2% 0.158 72.3)". One that is not opaque ends with its opacity. */
#define FERROLIGHT_NOTATION_HEX 1u
#define FERROLIGHT_NOTATION_RGB 2u
#define FERROLIGHT_NOTATION_HSL 3u
#define FERROLIGHT_NOTATION_OKLCH 4u

/* Image format codes: how an image's bytes are encoded. */
#define FERROLIGHT_IMAGE_PNG 1u
#define FERROLIGHT_IMAGE_TIFF 2u
#define FERROLIGHT_IMAGE_JPEG 3u
#define FERROLIGHT_IMAGE_GIF 4u
#define FERROLIGHT_IMAGE_HEIC 5u
#define FERROLIGHT_IMAGE_BMP 6u

/* UTF-8 text as a pointer and a length, one of a list. */
typedef struct FerrolightText {
    const uint8_t *text;
    size_t len;
} FerrolightText;

/*
 * Sets the person's own folders, such as Documents and Downloads, at the
 * `count` paths at `items` (UTF-8), wherever the system says they are. When
 * files.indexed_folders names the home folder (`~`),
 * ferrolight_core_index_folders also indexes them, so one moved out of the
 * home folder, as Documents moved to another drive, is found; one inside is
 * indexed with it, once. Takes effect the next time the folders are indexed.
 * False if `core` is null, `items` is null while `count` is not 0, or a path
 * is not UTF-8. `items` is null only when `count` is 0.
 */
bool ferrolight_core_set_own_folders(FerrolightCore *core, const FerrolightText *items, size_t count);

/*
 * Sets the computer's built-in drives, at the `count` paths at `items` (UTF-8),
 * and any other place on it a person keeps files outside the home folder, such
 * as /Users/Shared; never a USB or network drive, which is indexed only if the
 * person adds it. While files.indexed_folders names the home folder (`~`) and
 * files.built_in_drives is true, ferrolight_core_index_folders also indexes
 * them, leaving out the system's and programs' own folders in them and other
 * people's home folders; an indexed folder in one is still indexed once. Takes
 * effect the next time the folders are indexed. False as for
 * ferrolight_core_set_own_folders.
 */
bool ferrolight_core_set_drives(FerrolightCore *core, const FerrolightText *items, size_t count);

/*
 * Something copied: what the app hands to ferrolight_core_record_clipboard,
 * and what ferrolight_clipboard_entry_read gives back of a kept entry. Fields
 * the content kind does not use are null, zero or false.
 */
typedef struct FerrolightCopied {
    /* A FERROLIGHT_CONTENT_ code. */
    uint32_t content_kind;
    /* Text: the text. Rich text: its plain form, which is listed and searched. */
    const uint8_t *text;
    size_t text_len;
    /* Rich text: its HTML form; null if it has none. Bytes, kept as they are. */
    const uint8_t *html;
    size_t html_len;
    /* Rich text: its RTF form; null if it has none. Bytes, kept as they are. */
    const uint8_t *rtf;
    size_t rtf_len;
    /* An image: its encoded bytes, kept as they are. */
    const uint8_t *image;
    size_t image_len;
    /* An image: a FERROLIGHT_IMAGE_ code. */
    uint32_t image_format;
    /* An image: its size in pixels; 0 by 0 when it is not known. */
    uint32_t image_width;
    uint32_t image_height;
    /* Files and folders: their full paths, UTF-8, `path_count` of them. */
    const FerrolightText *paths;
    size_t path_count;
    /* The app it was copied from: its stable identifier, such as a bundle identifier; empty if not known. */
    const uint8_t *source_app_id;
    size_t source_app_id_len;
    /* The app it was copied from: its name as the person sees it; empty if not known. */
    const uint8_t *source_app_name;
    size_t source_app_name_len;
    /* When it was copied, in milliseconds since 1970-01-01 UTC. */
    int64_t copied_at_ms;
    /*
     * Whether the app that copied it marked it as concealed (as password
     * managers mark passwords) or as transient (to be pasted once). Such a
     * copy is never kept, and the app should not read its content at all: its
     * content kind may then be FERROLIGHT_CONTENT_NONE, with nothing else set.
     * Always false in what ferrolight_clipboard_entry_read gives back.
     */
    bool concealed;
    bool transient;
} FerrolightCopied;

/*
 * Opens the clipboard history kept in the folder at `data_dir` (UTF-8,
 * `data_dir_len` bytes) with the 32-byte `key` (`key_len` must be 32), creating
 * the folder and an empty history there if there is none, and returns a
 * FERROLIGHT_OPEN_CLIPBOARD_ code. A history open before is closed first,
 * whatever this returns. The core keeps only keys derived from `key` and
 * overwrites its copy of `key` with zeros; the app wipes its own. On
 * FERROLIGHT_OPEN_CLIPBOARD_WRONG_KEY or _DAMAGED, the history cannot be read
 * with this key: erase it with ferrolight_core_erase_clipboard and open again
 * to start over. Reads the whole history's list, which for a full one takes
 * well under a second.
 */
uint32_t ferrolight_core_open_clipboard(FerrolightCore *core, const uint8_t *data_dir, size_t data_dir_len, const uint8_t *key, size_t key_len);

/*
 * Closes the clipboard history, if one is open, as when the person turns it
 * off: nothing is recorded or listed until it is opened again, and what it
 * holds stays on disk, encrypted, for then. Closing when none is open does
 * nothing. Returns false only if `core` is null.
 */
bool ferrolight_core_close_clipboard(FerrolightCore *core);

/*
 * Closes the clipboard history, if one is open, and deletes the one kept in
 * the folder at `data_dir` (UTF-8, `data_dir_len` bytes) with every entry and
 * setting in it, so the next ferrolight_core_open_clipboard there starts an
 * empty one, with any key. Other files in the folder are left alone. For a
 * history whose key is lost or that is damaged. Returns true once deleted,
 * also when there was none; false if `core` is null, `data_dir` is empty or
 * not UTF-8, or a file could not be deleted.
 */
bool ferrolight_core_erase_clipboard(FerrolightCore *core, const uint8_t *data_dir, size_t data_dir_len);

/*
 * Records something copied in the open history, and returns a
 * FERROLIGHT_RECORD_CLIPBOARD_ code; on _ADDED or _MOVED_TO_TOP, writes the
 * entry's id to `id` unless it is null. Copying the same content again, from
 * any app, moves its entry to the top instead of keeping it twice. Recording
 * also forgets unpinned entries copied before the retention period, and the
 * least recently copied unpinned entries when more than 5,000 entries or 1 GiB
 * would be kept. Writes the database; call it off the thread that draws the interface.
 *
 * An entry is listed by its preview: the start of its text, or of rich text's
 * plain form, on one line of at most 200 characters ("Blank text" for nothing
 * but spaces); the names of its files and folders, separated by commas; or,
 * for an image, "Image" and its size in pixels when known ("Image 640 × 480").
 */
uint32_t ferrolight_core_record_clipboard(FerrolightCore *core, const FerrolightCopied *copied, int64_t *id);

/* One clipboard entry, whole, owning its bytes. Opaque. */
typedef struct FerrolightClipboardEntry FerrolightClipboardEntry;

/*
 * Entry `id` (a Result's entry_id) of the open history, whole, as when the
 * person chooses it to paste: its text, every form of rich text, an image's
 * bytes or its files' paths, with its source app and time. Returns null if
 * `core` is null, no history is open, it holds no such entry (it was deleted,
 * cleared or forgotten since it was listed), or the entry could not be read;
 * otherwise free it with ferrolight_clipboard_entry_free. Reads and decrypts
 * the entry, which for a large image takes a few milliseconds.
 */
FerrolightClipboardEntry *ferrolight_core_clipboard_entry(const FerrolightCore *core, int64_t id);

/*
 * Writes what `entry` holds to `out` and returns true: its content kind and
 * the fields that kind uses, the source app's identifier and name (empty if
 * not known) and when it was last copied; fields the kind does not use, and
 * concealed and transient, are null, zero or false. Returns false, writing
 * nothing, if `entry` or `out` is null. Every pointer written stays valid
 * until the entry is freed.
 */
bool ferrolight_clipboard_entry_read(const FerrolightClipboardEntry *entry, FerrolightCopied *out);

/* Frees an entry and its bytes. Null is ignored. */
void ferrolight_clipboard_entry_free(FerrolightClipboardEntry *entry);

/*
 * Writes `colour`, as a FerrolightResult's `colour` gives it, in the notation
 * the FERROLIGHT_NOTATION_ code `notation` names, to the `capacity` bytes at
 * `out`, as UTF-8 with no zero after it, and returns its length: at most 40
 * bytes. Writes nothing and returns 0 if `out` is null or too small, or the
 * code is unknown. Reads nothing; needs no core.
 */
size_t ferrolight_write_colour(uint32_t colour, uint32_t notation, uint8_t *out, size_t capacity);

/*
 * Managing the open history. Each of these returns false, changing nothing,
 * if `core` is null or no history is open, and the ones that write the
 * database also if it could not be written.
 */

/*
 * Pins (`pinned` true) or unpins clipboard entry `id`. A pinned entry is listed
 * before the others, is never forgotten for its age or to make room, and is
 * kept by ferrolight_core_clear_clipboard. Returns true if the history holds
 * the entry; false also for a notice's entry_id, 0.
 */
bool ferrolight_core_pin_clipboard_entry(FerrolightCore *core, int64_t id, bool pinned);

/*
 * Deletes clipboard entry `id`, pinned or not. Returns true if the history held
 * it. It is gone from the disk at once, and is held in memory, encrypted, until
 * ferrolight_core_forget_deleted_clipboard_entries, so it can be put back.
 */
bool ferrolight_core_delete_clipboard_entry(FerrolightCore *core, int64_t id);

/*
 * Puts back the entry deleted last, as it was and where it was, and returns its
 * id; called again, the one deleted before it. Returns the id of the entry
 * holding the same if it was copied again since, and 0 when there is none to
 * put back.
 */
int64_t ferrolight_core_undo_delete_clipboard_entry(FerrolightCore *core);

/*
 * Forgets the entries deleted, so they can no longer be put back: call it once
 * the person has gone on to something else. Clearing or closing the history
 * does it too. Returns true once done.
 */
bool ferrolight_core_forget_deleted_clipboard_entries(FerrolightCore *core);

/* Deletes every entry that is not pinned. Returns true once done. */
bool ferrolight_core_clear_clipboard(FerrolightCore *core);

/* Deletes every entry, pinned or not. Returns true once done. */
bool ferrolight_core_clear_clipboard_everything(FerrolightCore *core);

/*
 * Pauses (`paused` true) or resumes recording: while paused, every copy is
 * refused with FERROLIGHT_RECORD_CLIPBOARD_PAUSED. The history remembers it,
 * so it is still paused when opened again. Returns true once done.
 */
bool ferrolight_core_set_clipboard_paused(FerrolightCore *core, bool paused);

/* Whether recording is paused; false also if `core` is null or no history is open. Quick. */
bool ferrolight_core_clipboard_paused(const FerrolightCore *core);

/*
 * Keeps unpinned clipboard entries for `days` days after they were last copied
 * (30 until this is called), for the history open now and any opened later;
 * the history does not remember it, so the app sets it from its settings each
 * time it starts. Entries past the period are forgotten at once, when a
 * history is opened, whenever something is recorded and before the clipboard
 * Scope lists entries, by the system clock. Returns false, changing nothing,
 * if `core` is null or `days` is 0; true otherwise, also with no history open.
 */
bool ferrolight_core_set_clipboard_retention(FerrolightCore *core, uint32_t days);

/*
 * Settings. Every setting lives in one plain-text TOML file, settings.toml,
 * in the data directory (ADR 0005), which a person can also edit in a text
 * editor. The settings window reads the settings from the core and changes
 * them through it; it never writes the file itself. Changing a setting
 * changes only its value in the file, keeping comments, layout and lines the
 * core does not know.
 *
 * Each setting is named by a dotted key (UTF-8, never NUL-terminated):
 *
 *   general.hotkey                   text: modifier keys and one key joined
 *                                    with +, such as "Option+Space"
 *   general.theme                    text: "system", "light" or "dark"
 *   general.start_at_login           true or false
 *   general.show_preview             true or false; read and changed with
 *                                    ferrolight_core_show_preview and
 *                                    ferrolight_core_set_show_preview
 *   files.indexed_folders            list of folders, each "~", "~/..." or a
 *                                    full path
 *   files.built_in_drives            true or false
 *   files.excluded_folders           list of folders, as above
 *   clipboard.keep_history           true or false; not set until the person
 *                                    has been asked
 *   clipboard.keep_days              number, 1 to 365
 *   clipboard.hotkey                 text as general.hotkey, which it cannot
 *                                    be the same as; empty for none
 *   windows.show_in_search           true or false
 *   windows.hotkey                   text as clipboard.hotkey
 *   web.search_engine                text: "google", "duckduckgo", "bing",
 *                                    "brave", "ecosia" or "kagi"
 *   privacy.download_exchange_rates  true or false
 *
 * The Quicklinks, web.quicklinks in the file, are not read or changed by key but
 * with ferrolight_settings_quicklink and ferrolight_core_change_quicklink; the
 * Snippets, snippets in the file, with ferrolight_settings_snippet and
 * ferrolight_core_change_snippet; and the Keywords and hotkeys of other Items,
 * items in the file, with ferrolight_settings_item and
 * ferrolight_core_change_item.
 *
 * The core applies the Quicklinks, the Snippets, every Keyword, the search engine (the web search row's note
 * and address),
 * the exchange-rate setting (ferrolight_core_exchange_rates_due is false while
 * it is off), clipboard.keep_days (as ferrolight_core_set_clipboard_retention
 * would) and, once ferrolight_core_index_folders was called, the indexed and
 * excluded folders and the built-in drives itself, as soon as they change. The
 * interface applies the others.
 *
 * A value the core cannot use, such as a theme it does not know, gives that
 * setting its default and is reported as a problem with its line; every other
 * setting still applies. A file that is not TOML at all gives every setting its
 * default, is reported as damaged, and is never written over: fix it in a text
 * editor and reload, or reset it.
 */

/* The settings at one moment, owning their text. Opaque. */
typedef struct FerrolightSettings FerrolightSettings;

/*
 * Something in the settings file that could not be used. The text stays valid
 * until its settings are freed.
 */
typedef struct FerrolightSettingsProblem {
    /* The dotted key of the setting, or a table's name; empty for the whole file. */
    const uint8_t *key;
    size_t key_len;
    /* What is wrong, in a sentence a person can act on. */
    const uint8_t *message;
    size_t message_len;
    /* The line it is on, counting from 1; 0 when not known. */
    uint32_t line;
} FerrolightSettingsProblem;

/*
 * A Quicklink of the settings: what ferrolight_settings_quicklink gives, its
 * text valid until its settings are freed, and what
 * ferrolight_core_change_quicklink takes, copied during the call.
 */
typedef struct FerrolightQuicklink {
    /* The name shown and searched for, such as "Google". */
    const uint8_t *name;
    size_t name_len;
    /* The one word that finds it at once, such as "g"; empty for none. */
    const uint8_t *keyword;
    size_t keyword_len;
    /* What it opens, with `{query}` where the words typed for it go. */
    const uint8_t *address;
    size_t address_len;
    /*
     * The keys that open it from any app, or show its Keyword in the search
     * field when it takes words, as text such as general.hotkey; empty for none.
     */
    const uint8_t *hotkey;
    size_t hotkey_len;
} FerrolightQuicklink;

/*
 * A Snippet of the settings (ADR 0021): what ferrolight_settings_snippet gives,
 * its text valid until its settings are freed, and what
 * ferrolight_core_change_snippet takes, copied during the call.
 */
typedef struct FerrolightSnippet {
    /* The name shown and searched for, which no other Snippet has. */
    const uint8_t *name;
    size_t name_len;
    /*
     * What it pastes: plain text with its placeholders as written, its line ends
     * each one line feed when given; any line ends when taken.
     */
    const uint8_t *text;
    size_t text_len;
    /* The one word that finds it at once, such as "addr"; empty for none. */
    const uint8_t *keyword;
    size_t keyword_len;
    /* The keys that paste it into any app, as general.hotkey; empty for none. */
    const uint8_t *hotkey;
    size_t hotkey_len;
} FerrolightSnippet;

/*
 * An app, file, folder, settings page or Command with a Keyword, a hotkey or
 * both (ADR 0020): what ferrolight_settings_item gives, its text valid until its
 * settings are freed, and what ferrolight_core_change_item takes, copied during
 * the call. A Quicklink and a Snippet have their own, above.
 */
typedef struct FerrolightItemKeys {
    /* What to call it where it is listed, even when it is gone. */
    const uint8_t *name;
    size_t name_len;
    /* Where it is: the locator its Results have. */
    const uint8_t *locator;
    size_t locator_len;
    /* The one word that finds it at once, such as "ps"; empty for none. */
    const uint8_t *keyword;
    size_t keyword_len;
    /* The keys that open it from any app, as general.hotkey; empty for none. */
    const uint8_t *hotkey;
    size_t hotkey_len;
    /* A FERROLIGHT_KIND_ code. */
    uint32_t kind;
    /*
     * Whether it is not found any more, as when an app was removed or a drive is
     * not connected; false while the apps or files are still being listed.
     * Ignored by ferrolight_core_change_item.
     */
    bool gone;
} FerrolightItemKeys;

/*
 * The settings as they are now; they do not change when a setting does, so
 * read them again after changing one. Returns null if `core` is null or no
 * data directory is set; otherwise free them with ferrolight_settings_free.
 * Quick: copies what was read when the file was last loaded or changed.
 */
FerrolightSettings *ferrolight_core_settings(const FerrolightCore *core);

/* Frees settings and their text. Null is ignored. */
void ferrolight_settings_free(FerrolightSettings *settings);

/*
 * Writes the true-or-false setting `key` to `out` and returns true. Returns
 * false, writing nothing, if `settings` or `out` is null, `key` is not a
 * setting, the setting is not true-or-false, or it is not set
 * (clipboard.keep_history before the person has been asked).
 */
bool ferrolight_settings_bool(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, bool *out);

/* Writes the number setting `key` to `out` and returns true; false, as ferrolight_settings_bool. */
bool ferrolight_settings_number(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, uint32_t *out);

/*
 * The text setting `key`, such as the hotkey or one of a setting's choices as
 * written in the file, valid until `settings` is freed. Writes its length to
 * `len` if `len` is not null. Returns null, writing 0, if `settings` is null,
 * `key` is not a setting or the setting is not text; also when the text is
 * empty, as clipboard.hotkey is until keys are chosen.
 */
const uint8_t *ferrolight_settings_text(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, size_t *len);

/* How many items the list setting `key` holds; 0 if it is not a list setting. */
size_t ferrolight_settings_list_count(const FerrolightSettings *settings, const uint8_t *key, size_t key_len);

/*
 * Item `index` of the list setting `key`, valid until `settings` is freed,
 * with its length written to `len` if `len` is not null. Returns null, writing
 * 0, if there is no such item.
 */
const uint8_t *ferrolight_settings_list_item(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, size_t index, size_t *len);

/* How many problems the settings file had when it was last read; 0 if `settings` is null. */
size_t ferrolight_settings_problem_count(const FerrolightSettings *settings);

/*
 * Writes problem `index` to `out` and returns true, in the order of the file's
 * lines. Returns false, writing nothing, if `settings` or `out` is null or
 * there is no such problem.
 */
bool ferrolight_settings_problem(const FerrolightSettings *settings, size_t index, FerrolightSettingsProblem *out);

/*
 * How many Quicklinks there are, 0 if `settings` is null: those the settings
 * file lists, or the ones that come with Ferrolight while it lists none.
 */
size_t ferrolight_settings_quicklink_count(const FerrolightSettings *settings);

/*
 * Writes Quicklink `index` to `out` and returns true, in the order of the file.
 * Returns false, writing nothing, if `settings` or `out` is null or there is no
 * such Quicklink. One left out for a mistake is among the problems instead.
 */
bool ferrolight_settings_quicklink(const FerrolightSettings *settings, size_t index, FerrolightQuicklink *out);

/*
 * How many Snippets the settings file lists, 0 if `settings` is null.
 */
size_t ferrolight_settings_snippet_count(const FerrolightSettings *settings);

/*
 * Writes Snippet `index` to `out` and returns true, in the order of their names.
 * Returns false, writing nothing, if `settings` or `out` is null or there is no
 * such Snippet. One left out for a mistake is among the problems instead.
 */
bool ferrolight_settings_snippet(const FerrolightSettings *settings, size_t index, FerrolightSnippet *out);

/*
 * How many Items other than Quicklinks and Snippets have a Keyword or a hotkey in the
 * settings file, 0 if `settings` is null.
 */
size_t ferrolight_settings_item_count(const FerrolightSettings *settings);

/*
 * Writes Item `index` to `out` and returns true, in the order of the file.
 * Returns false, writing nothing, if `settings` or `out` is null or there is no
 * such Item. One left out for a mistake is among the problems instead.
 */
bool ferrolight_settings_item(const FerrolightSettings *settings, size_t index, FerrolightItemKeys *out);

/*
 * Whether the settings file is not TOML at all, so every setting has its
 * default and none can be changed until it is fixed or reset. False if
 * `settings` is null.
 */
bool ferrolight_settings_damaged(const FerrolightSettings *settings);

/*
 * Where the settings file is, for opening it in a text editor, valid until
 * `settings` is freed, with its length written to `len` if `len` is not null.
 * Returns null, writing 0, if `settings` is null.
 */
const uint8_t *ferrolight_settings_path(const FerrolightSettings *settings, size_t *len);

/*
 * Why the last change asked for through ferrolight_core_set_setting_* was
 * refused, in words a person can act on (such as that a hotkey needs a
 * modifier key), valid until `settings` is freed. Writes its length to `len`
 * if `len` is not null. Returns null, writing 0, if `settings` is null, that
 * change was saved, or the settings were reloaded or reset since.
 */
const uint8_t *ferrolight_settings_refusal(const FerrolightSettings *settings, size_t *len);

/* What ferrolight_core_set_setting_* returns: the setting is changed and saved, and applied. */
#define FERROLIGHT_SET_SETTING_SAVED 0u
/* The key is not a setting. Nothing was changed. */
#define FERROLIGHT_SET_SETTING_UNKNOWN_KEY 1u
/* The setting takes another kind of value. Nothing was changed. */
#define FERROLIGHT_SET_SETTING_WRONG_TYPE 2u
/* The value is not one the setting can take, or text that is not UTF-8. Nothing was changed. */
#define FERROLIGHT_SET_SETTING_INVALID 3u
/* The file is not TOML, so it was not changed: fix it, or reset it. */
#define FERROLIGHT_SET_SETTING_DAMAGED 4u
/* A null core, no data directory set, a null list, or the file could not be written. */
#define FERROLIGHT_SET_SETTING_FAILED 5u

/*
 * Changes setting `key` to `value` and saves it, reading the file again first
 * so that an edit made in a text editor since is kept. Text is written one
 * way: a choice in lower case, a hotkey with its modifiers in a fixed order.
 * Returns a FERROLIGHT_SET_SETTING_ code. Writes one small file.
 */
uint32_t ferrolight_core_set_setting_bool(FerrolightCore *core, const uint8_t *key, size_t key_len, bool value);
uint32_t ferrolight_core_set_setting_number(FerrolightCore *core, const uint8_t *key, size_t key_len, uint32_t value);
uint32_t ferrolight_core_set_setting_text(FerrolightCore *core, const uint8_t *key, size_t key_len, const uint8_t *value, size_t value_len);
/* `items` is null only when `count` is 0; each item is UTF-8. */
uint32_t ferrolight_core_set_setting_list(FerrolightCore *core, const uint8_t *key, size_t key_len, const FerrolightText *items, size_t count);

/*
 * Changes the Quicklink whose address is the `address_len` bytes at `address`,
 * as ferrolight_settings_quicklink gave it, to the one at `link`; removes it when
 * `link` is null; and with no address (`address_len` is 0) adds `link` at the end.
 * Saves it as the calls above save a setting; the first change to a file that
 * lists none writes them all. Returns a FERROLIGHT_SET_SETTING_ code:
 * FERROLIGHT_SET_SETTING_INVALID, with ferrolight_settings_refusal saying why,
 * when the Keyword is taken or not one word starting with a letter, when the
 * address has `{query}` in it and there is no Keyword, when another Quicklink
 * has the address, when the address may not be opened (it must start with a
 * scheme such as https: or an app's own, and never file:, javascript:, vbscript:,
 * data:, shell:, ms-msdt:, search-ms:, search: or url:, it has no space, a web
 * address has no backslash, and `{query}` cannot be in the name of the site),
 * when the hotkey is taken or cannot be one, when no Quicklink in the file has `address` any more, and when there is
 * neither an address nor a `link`.
 */
uint32_t ferrolight_core_change_quicklink(FerrolightCore *core, const uint8_t *address, size_t address_len, const FerrolightQuicklink *link);

/*
 * Changes the Snippet called the `name_len` bytes at `name`, as
 * ferrolight_settings_snippet gave it, to the one at `snippet`; removes it when
 * `snippet` is null; and with no name (`name_len` is 0) adds `snippet`. Saves it
 * as the calls above save a setting, and returns a FERROLIGHT_SET_SETTING_ code:
 * FERROLIGHT_SET_SETTING_INVALID, with ferrolight_settings_refusal saying why,
 * when it has no name or another Snippet has it, in any case; when its text is
 * blank or has more than 10,000 characters; when the Keyword or the hotkey is
 * taken or cannot be one; when no Snippet in the file is called `name` any more;
 * and when there is neither a name nor a `snippet`.
 */
uint32_t ferrolight_core_change_snippet(FerrolightCore *core, const uint8_t *name, size_t name_len, const FerrolightSnippet *snippet);

/*
 * What ferrolight_core_fill_snippet fills the placeholders of a Snippet with,
 * copied during the call.
 */
typedef struct FerrolightFilling {
    /* For `{date}`: today in the system's own format, such as "1 Jan 2027". */
    const uint8_t *date;
    size_t date_len;
    /* For `{time}`: now in the system's own format, such as "15:05". */
    const uint8_t *time;
    size_t time_len;
    /* For `{isodate}`: today as "2027-01-01". */
    const uint8_t *iso_date;
    size_t iso_date_len;
    /* For `{clipboard}`: the text on the clipboard; null leaves it as written. */
    const uint8_t *clipboard;
    size_t clipboard_len;
} FerrolightFilling;

/* A Snippet filled in, owning its text. Opaque. */
typedef struct FerrolightSnippetText FerrolightSnippetText;

/*
 * The text of the Snippet called the `name_len` bytes at `name` with its
 * placeholders filled in, each once: what is filled in is not looked at again.
 * Every other brace stays as written, and a placeholder after a `\` loses only
 * that. Ask first with no clipboard text, which is also what a Preview shows, and
 * read the clipboard only when ferrolight_snippet_text_asks_for_clipboard says
 * the Snippet needs it. Returns null if there is no such Snippet, or `core` or
 * `filling` is null; free it with ferrolight_snippet_text_free. Never write the
 * text to a file or a log.
 */
FerrolightSnippetText *ferrolight_core_fill_snippet(const FerrolightCore *core, const uint8_t *name, size_t name_len, const FerrolightFilling *filling);

/*
 * The text, valid until `filled` is freed, with its length written to `len` if
 * `len` is not null. Returns null, writing 0, if `filled` is null.
 */
const uint8_t *ferrolight_snippet_text(const FerrolightSnippetText *filled, size_t *len);

/* Whether the Snippet has `{clipboard}` in it, filled in or not; false for null. */
bool ferrolight_snippet_text_asks_for_clipboard(const FerrolightSnippetText *filled);

/* Frees a filled-in Snippet; does nothing for null. */
void ferrolight_snippet_text_free(FerrolightSnippetText *filled);

/*
 * Gives the Item of the Kind and at the locator in `item` the Keyword and the
 * hotkey in it, in place of any it has; with neither, takes it off the list.
 * Saves it as the calls above save a setting, and returns a
 * FERROLIGHT_SET_SETTING_ code: FERROLIGHT_SET_SETTING_INVALID, with
 * ferrolight_settings_refusal saying why, when the Keyword or the hotkey is one
 * that anything in Ferrolight has already, which the reason names, when the
 * Keyword is not one word starting with a letter, when the hotkey cannot be one,
 * when it has no name or locator, or when it is a Quicklink, a Snippet or no Item.
 */
uint32_t ferrolight_core_change_item(FerrolightCore *core, const FerrolightItemKeys *item);

/*
 * What to do when the keys written as the `hotkey_len` bytes at `hotkey` are
 * pressed in any app: the hotkey of an Item, as the settings give it. There is one Result, to be chosen as if Enter were pressed on it: an Item
 * is opened, a Snippet pasted, a Command run or, if it asks first, asked about in
 * the search window, and a `fill` put in the search field. When the Item is gone, the
 * Result is a notice that names it (see `choosable`), to be shown in the search
 * window. There are none when nothing has those keys. Once it is opened, record
 * it with ferrolight_core_record_pick and an empty Query: that counts as a use
 * and is no Pick, as nothing was typed. Returns null if `core` is null; free the
 * Results with ferrolight_results_free.
 */
FerrolightResults *ferrolight_core_hotkey(const FerrolightCore *core, const uint8_t *hotkey, size_t hotkey_len);

/*
 * Reads the settings file again, such as after it was edited in a text editor,
 * and applies it. Returns false if `core` is null or no data directory is set.
 */
bool ferrolight_core_reload_settings(FerrolightCore *core);

/*
 * Replaces the settings file with one giving every setting its default, keeping
 * the old file beside it as settings.toml.old, and applies it. Returns false if
 * `core` is null, no data directory is set, or the file could not be written.
 */
bool ferrolight_core_reset_settings(FerrolightCore *core);

/*
 * Whether first-run setup is still to be gone through on this computer: true
 * until ferrolight_core_finish_setup has recorded it in the data directory.
 * The record is kept beside settings.toml, never in it, so a settings file
 * copied from another computer still leads to setup; resetting the settings
 * does not bring setup back. False if `core` is null or no data directory is set.
 */
bool ferrolight_core_setup_due(const FerrolightCore *core);

/*
 * Records in the data directory that first-run setup was finished, so
 * ferrolight_core_setup_due is false from now on. Returns false if `core` is
 * null, no data directory is set, or the record could not be written. Writes
 * one small file.
 */
bool ferrolight_core_finish_setup(FerrolightCore *core);

/*
 * Whether the app, at `version` (such as "1.4.0"), may offer to move itself to
 * the computer's applications folder: true until
 * ferrolight_core_decline_move_offer has recorded that the offer was turned
 * down for that same version, so each version asks at most once. The record is
 * kept beside settings.toml, never in it. False if `core` is null or no data
 * directory is set. Reads one small file.
 */
bool ferrolight_core_move_offer_due(const FerrolightCore *core, const uint8_t *version, size_t version_len);

/*
 * Records in the data directory that the offer to move was turned down for
 * `version`, so ferrolight_core_move_offer_due is false for it from now on.
 * Returns false if `core` is null, no data directory is set, or the record
 * could not be written. Writes one small file.
 */
bool ferrolight_core_decline_move_offer(FerrolightCore *core, const uint8_t *version, size_t version_len);

#ifdef __cplusplus
}
#endif

#endif /* FERROLIGHT_H */
