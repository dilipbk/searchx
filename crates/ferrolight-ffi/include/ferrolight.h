/*
 * The C-compatible boundary of the Ferrolight core (ADR 0004).
 *
 * Written by hand to match crates/ferrolight-ffi/src/lib.rs; a test in that
 * crate checks that each exported function and code is declared here.
 *
 * Text crosses as UTF-8 pointer and length pairs, never NUL-terminated. A null
 * pointer reads as empty text, whatever its length. Bytes that are not UTF-8 are
 * read with U+FFFD replacement characters. No call lets a failure inside the
 * core escape: a call that fails returns false, zero or null instead.
 *
 * Threads: any number of ferrolight_core_search calls may run on one core at
 * the same time. ferrolight_core_replace_items and ferrolight_core_free need the
 * core to themselves: the caller makes sure no other call on that core runs
 * meanwhile. Results belong to whoever searched; each Results handle is read by
 * one thread at a time and stays valid, with all its text, until it is freed,
 * even after the core's Items are replaced or the core itself is freed.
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
 */
#define FERROLIGHT_KIND_APP 0u
#define FERROLIGHT_KIND_FILE 1u
#define FERROLIGHT_KIND_FOLDER 2u

/*
 * Tier codes: how well an Item's name matches a Query, best (lowest) first.
 * Loose Results come back only when nothing matched in a better Tier.
 */
#define FERROLIGHT_TIER_EXACT_NAME 0u
#define FERROLIGHT_TIER_NAME_PREFIX 1u
#define FERROLIGHT_TIER_WORD_PREFIX 2u
#define FERROLIGHT_TIER_INITIALS 3u
#define FERROLIGHT_TIER_SUBSTRING 4u
#define FERROLIGHT_TIER_LOOSE 5u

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
 * disk; a first reading adds its files and folders only once it is done.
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
    const uint8_t *name;
    size_t name_len;
    const uint8_t *locator;
    size_t locator_len;
    /* A FERROLIGHT_KIND_ code. */
    uint32_t kind;
    /* A FERROLIGHT_TIER_ code. */
    uint32_t tier;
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

/* The version of this boundary: 3. Check it before making any other call. */
uint32_t ferrolight_abi_version(void);

/* Creates a core holding no Items. Null only if it could not be created. */
FerrolightCore *ferrolight_core_new(void);

/* Frees a core. Null is ignored. Needs the core to itself. */
void ferrolight_core_free(FerrolightCore *core);

/*
 * Replaces every Item of the Kind with code `kind` by the `count` Items at
 * `items`; Items of other Kinds are kept. Returns false, changing nothing, if
 * `core` is null, the Kind code is unknown or `items` is null while `count` is
 * not zero. Needs the core to itself.
 */
bool ferrolight_core_replace_items(FerrolightCore *core, uint32_t kind, const FerrolightItem *items, size_t count);

/*
 * Searches for the Query of `query_len` bytes at `query`, returning at most
 * `limit` Results, best first. An empty or blank Query has no Results. Returns
 * null if `core` is null or the search failed; otherwise free the Results with
 * ferrolight_results_free. May run alongside other searches on the same core.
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
 * are forgotten.
 *
 * `data_dir` (UTF-8, `data_dir_len` bytes) is where the index is saved: now and
 * then while it changes, when indexing stops, and on ferrolight_core_save_index.
 * A saved index of the same folder found there is loaded before this returns,
 * so it can be searched at once. Null or empty means the index is never saved.
 *
 * Everything else happens in the background; ferrolight_core_index_status says
 * what. Returns a FERROLIGHT_INDEX_FOLDER_ code.
 */
uint32_t ferrolight_core_index_folder(FerrolightCore *core, const uint8_t *root, size_t root_len, const uint8_t *data_dir, size_t data_dir_len);

/*
 * Writes the file index's status to `out` and returns true. Returns false,
 * writing nothing, if `core` or `out` is null. It does not wait for a reading of
 * the folder to finish, so it may be called often.
 */
bool ferrolight_core_index_status(const FerrolightCore *core, FerrolightIndexStatus *out);

#ifdef __cplusplus
}
#endif

#endif /* FERROLIGHT_H */
