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
 * itself is freed.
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
 * path; a file's or folder's is its full path, starting with the indexed folder's
 * path exactly as it was given. A package, such as an app or a Photos library
 * found in the indexed folder, is a file.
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
 */
#define FERROLIGHT_KIND_APP 0u
#define FERROLIGHT_KIND_FILE 1u
#define FERROLIGHT_KIND_FOLDER 2u
#define FERROLIGHT_KIND_ANSWER 3u

/*
 * Tier codes: how well an Item's name matches a Query, best (lowest) first.
 * Loose Results come back only when nothing matched in a better Tier. An answer
 * is matched by no name, so its Tier code is FERROLIGHT_TIER_NONE.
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
     * rates or a time zone; empty for an Item and for an answer without one.
     */
    const uint8_t *note;
    size_t note_len;
    /*
     * Text shown before the name in a quieter style: for a recalled
     * calculation, its Query and an equals sign ("120 + 15% ="), so the name
     * is its answer alone; empty for everything else.
     */
    const uint8_t *lead;
    size_t lead_len;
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

/* The version of this boundary: 5. Check it before making any other call. */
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
 * `core` is null, the Kind code is not FERROLIGHT_KIND_APP or `items` is null
 * while `count` is not zero: only apps are given to the core this way, and files
 * and folders come from ferrolight_core_index_folder.
 */
bool ferrolight_core_replace_items(FerrolightCore *core, uint32_t kind, const FerrolightItem *items, size_t count);

/*
 * Searches for the Query of `query_len` bytes at `query`, returning at most
 * `limit` Results, best first. An empty or blank Query has no Results. Returns
 * null if `core` is null or the search failed; otherwise free the Results with
 * ferrolight_results_free.
 *
 * When the Query is calculable (a calculation, a conversion, a time in another
 * zone, a count of days), its Instant Answer is the first Result, of Kind
 * FERROLIGHT_KIND_ANSWER, ahead of every app, file and folder; it counts toward
 * `limit`. "Now" is read from the system clock in the system's time zone.
 */
FerrolightResults *ferrolight_core_search(const FerrolightCore *core, const uint8_t *query, size_t query_len, size_t limit);

/* The number of Results; zero for null. */
size_t ferrolight_results_count(const FerrolightResults *results);

/*
 * Writes Result `index` (0 is the best) to `out` and returns true. Returns false,
 * writing nothing, if `results` or `out` is null or `index` is not below the count.
 */
bool ferrolight_results_get(const FerrolightResults *results, size_t index, FerrolightResult *out);

/* Frees Results and their text. Null is ignored. */
void ferrolight_results_free(FerrolightResults *results);

/*
 * Starts indexing the folder at `root` (UTF-8, `root_len` bytes): every file and
 * folder in it is found by name, and the index follows changes on disk until the
 * core is freed or another folder is indexed. Files and folders indexed before
 * are forgotten. What is skipped (the contents of dependency, build and cache
 * folders, of dot folders and of packages; dotfiles found only by a Query that
 * starts with a dot) is decided by the core.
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
 * Instant Answers keep two small files of their own in a data directory: the
 * exchange rates last downloaded and the calculation history. Until one is set,
 * no exchange rates are kept, so currency conversions have no answer, and no
 * calculation is recorded; everything else is answered all the same.
 */

/*
 * Keeps the exchange rates and the calculation history in the folder at
 * `data_dir` (UTF-8, `data_dir_len` bytes), created when first written, and
 * loads what is saved there now. Returns false, changing nothing, if `core` is
 * null or `data_dir` is empty or not UTF-8. Reads two small files, so it is
 * quick; it is separate from the file index's data directory, which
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
 * The exchange rates are the only thing Ferrolight downloads. The core decides
 * when and reads what comes back; the app does the request:
 *
 * 1. Now and then (at launch, then about once an hour), and only while the
 *    person allows the download, the app asks ferrolight_core_exchange_rates_due.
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
 * set and it holds none, or the ones it holds were downloaded more than 24 hours
 * before now by the system clock (or more than 24 hours after it, so a clock
 * that was wrong is not waited out). False if `core` is null. Quick.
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
 * The calculation history: each calculation whose answer the person copied,
 * newest first, at most 100. A Query of `=` alone (spaces around it ignored)
 * recalls it: ferrolight_core_search then returns the history, newest first, as
 * Results of Kind FERROLIGHT_KIND_ANSWER whose name is the answer, led by
 * "Query =" in their lead, copying the answer, with the Query as the locator;
 * it finds no Items. While no calculation is kept (or no data directory is
 * set), `=` returns one notice instead (see FERROLIGHT_KIND_ANSWER): its name
 * "No calculations yet", its note "Press Return on an answer to keep it here",
 * nothing to copy, and `=` as its locator. The history is kept in the data
 * directory, in a plain file holding only the Queries and answers.
 */

/*
 * Records that the answer of `answer_len` bytes at `answer` was copied for the
 * calculation of `query_len` bytes at `query`: call it when the person chooses
 * an answer Result, with its locator and its copied text. It becomes the newest;
 * the same Query with the same answer recorded before moves to the top instead
 * of being kept twice, and the oldest past 100 is forgotten. The Query is kept
 * without the spaces around it. Returns true once recorded and saved; false,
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

#ifdef __cplusplus
}
#endif

#endif /* FERROLIGHT_H */
