# Searching each name's shape once: a prototype

Written on 2026-12-28, as a way to find files on every drive without the index costing too much memory and time. **Nothing here is built into Ferrolight.** It is a proposal with a measured prototype, for the owner to decide on.

## The idea

The file index keeps about 60 bytes describing each file's name, and a search tests every one of them. But names repeat, and the search does the same work again each time.

1. **One name, tested once.** Files with the same name always match a Query equally well; only how recently they changed tells them apart. So a name is described and tested once, with a list of the files that have it, most recent first.
2. **One shape, tested once.** `IMG_20240611_123456.jpg` and `IMG_20230102_080910.jpg` have the same *shape*, `IMG_00000000_000000.jpg`: the name with each digit written as 0. A Query with no digit in it cannot tell them apart, so one test of the shape decides for every photo.
3. **Digits compared as numbers.** For a Query with digits, shapes rule out most names first. The digits of the names left are packed two to a byte, and a number is looked for at every place in a name at once with a few bit operations, without writing the name out.

The Results are the same by construction, not nearly the same: a digit-free Query matches a shape exactly as it matches each name of that shape, and in a list ordered by time, once one file is not good enough to be kept, no older one is.

A shape that only one name has is kept as the plain name. So is a name with a character that folds to a digit, such as ².

## What it measured

600 Queries made from the names themselves (starts of names and words, middles, two words, left-out letters, typos), each with two limits and three Scopes: 7,200 comparisons a disk, 28,800 in all. **None differed from today's search.**

| Disk | Files and folders | Different names | Rows to search | Names data, today | With shapes | Usual search, today | With shapes | Slowest, today | With shapes |
|---|---|---|---|---|---|---|---|---|---|
| GitHub's Windows machine, all of `C:` | 1,441,968 | 29.0% | 26.2% | 176 MB | **97 MB** | 4.1 ms | **1.9 ms** | 42 ms | **19 ms** |
| GitHub's Linux machine, whole disk | 997,950 | 27.9% | 22.4% | 111 MB | **53 MB** | 1.9 ms | **0.7 ms** | 6.2 ms | **3.5 ms** |
| The development container, whole disk | 254,849 | 42.5% | 37.9% | 26 MB | **19 MB** | 0.70 ms | **0.39 ms** | 2.1 ms | **1.5 ms** |
| A made-up drive, mostly photos | 1,000,000 | 78.1% | 0.03% | 129 MB | **25 MB** | 1.87 ms | **0.15 ms** | 10.0 ms | **9.4 ms** |

"Usual" is the median of the Queries' medians; "slowest" is the slowest Query's median. On the photo drive, a Query with no digit takes 0.03 ms in place of 1.9 ms.

The first step alone does about as well on the three real disks (91, 53 and 18 MB), and nothing for photos (130 MB, no faster). The second step is what helps a personal drive.

## What it does not show

- **No real personal drive was measured.** The three real disks belong to build machines, full of repeated developer files. The photo drive is made up, with 310 shapes; a real one has more variety, so expect less than its numbers.
- **Memory is calculated** from the size of each column and list, not read from a running app. It leaves out the list of what each folder holds, which stays as it is.
- **Changes were not built.** The prototype groups a finished index. Following files as they are added, renamed and removed needs the lists kept in order, a way to find a shape by its text, and a new saved-index format.
- **The slowest Queries can still pass 10 ms** on a large disk. The slowest one on Windows was `_ii_.`, which no one types, but the typo `mircosof` took 15 to 20 ms today, and about 12 ms with shapes.
- **The speed gate is kinder than a real disk.** It uses made-up names, and its slowest Query takes 4.6 ms on the same kind of Windows machine with 1,000,000 files. Names like real ones have since been added to it ([how](../../../crates/ferrolight-core/tests/names/README.md)).

## Is it new?

Each part has been used somewhere. Storing a repeated text once is an old technique. Splitting text into a template and its numbers, and searching the template first, is how [CLP](https://www.usenix.org/conference/osdi21/presentation/rodrigues) searches compressed logs (OSDI 2021).

A few web searches found no launcher or file search that tests a name's shape once for all the files that have it, nor the exact-Results rule for ranked matches. That is not proof that nobody has done it. How Everything stores names inside is not published; [a forum post](https://www.voidtools.com/forum/viewtopic.php?t=9463) describes a list of all file names.

CLP's authors hold US patents on compressing and searching log messages ([11593373](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11593373) and later ones). They are about logs, and their claims were not studied here. They should be read before this ships.

## To measure it again

The prototype is `crates/ferrolight-core/src/proto.rs` in commit `a292053`, compiled only for tests. The runs are in the [Shape prototype workflow](https://github.com/dilipbk/searchx/actions/runs/52334668040).

```bash
PROTO_ROOT=/ cargo test --release -p ferrolight-core --lib proto -- --ignored --nocapture
```
