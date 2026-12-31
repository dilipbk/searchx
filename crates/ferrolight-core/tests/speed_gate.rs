//! The speed gate: the core answers a Query over one million file names in under 10 ms.
//!
//! The files are laid out in a folder tree built in memory, so the gate measures
//! searching, not reading the disk; `crawl.rs` measures that. It also prints the
//! memory the index takes per file and checks it stays within budget, times
//! the Queries again with as much learned as is ever kept (1,000 Items, each
//! picked for a Query), and once more after a third of the files, among them
//! most of the Items learned about, were removed and replaced.
//!
//! Those names are made up from a few patterns. A second index holds as many
//! files with names made from what real ones look like (`names/README.md`), and
//! is timed too, with a few more Queries that only such names make slow.
//!
//! Before each timing the Queries are run untimed for a while, so the machine
//! settles after the index is built or changed and the index is warm, as it is
//! when a person types. Each Query's median is then taken over rounds that run
//! every Query once, so a burst of noise from the machine is spread over every
//! Query's runs instead of landing on one Query's.
//!
//! Every table's Results are checked too, against a fingerprint of each one
//! recorded when the gate was last changed ([`RESULTS`]), so making the core
//! faster cannot change what it finds unnoticed.
//!
//! Ignored by plain `cargo test`; CI runs it in release mode with
//! `cargo test --release -p ferrolight-core --test speed_gate -- --ignored --nocapture`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use ferrolight_core::{Core, Corrected, FileType, Item, Keyword, Kind, Quicklink, Scope};

const FILES: usize = 1_000_000;
const FOLDERS: usize = 100_000;
const APPS: usize = 200;
/// The most memory the index may take per file, all in.
const MEMORY_PER_FILE: usize = 200;
const RUNS: usize = 15;
/// How long the Queries are run untimed before they are timed.
const WARM_UP: Duration = Duration::from_secs(1);
const LIMIT: usize = 50;
const BUDGET: Duration = Duration::from_millis(10);
/// As many Items as are ever learned about, and how many of them are apps.
const LEARNED: usize = 1000;
const LEARNED_APPS: usize = 50;
/// The files given a Keyword, besides every app.
const KEYWORD_FILES: usize = 300;

/// Counts live heap bytes so the gate can report memory per Item.
struct CountingAllocator;

static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE_BYTES.fetch_add(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE_BYTES.fetch_add(
            new_size as isize - layout.size() as isize,
            Ordering::Relaxed,
        );
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The slowest Query's median and the slowest single run across every table,
/// in nanoseconds, printed for scripts/measure-macos.sh as `measure:` lines.
static SLOWEST_MEDIAN_NS: AtomicU64 = AtomicU64::new(0);
static SLOWEST_RUN_NS: AtomicU64 = AtomicU64::new(0);

/// SplitMix64: a small fixed-seed generator, so every run sees the same names.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, words: &[&'a str]) -> &'a str {
        words[self.below(words.len())]
    }
}

const APP_WORDS: &[&str] = &[
    "Visual",
    "Studio",
    "Code",
    "Safari",
    "Notes",
    "Photo",
    "Booth",
    "Music",
    "Activity",
    "Monitor",
    "System",
    "Settings",
    "Terminal",
    "Preview",
    "Calendar",
    "Mail",
    "Messages",
    "Pages",
    "Numbers",
    "Keynote",
    "Final",
    "Cut",
    "Logic",
    "Pro",
    "Xcode",
    "Docker",
    "Desktop",
    "Slack",
    "Spotify",
    "Chrome",
    "Firefox",
    "Brave",
    "Arc",
    "Zoom",
    "Teams",
    "Word",
    "Excel",
    "PowerPoint",
    "Outlook",
    "OneNote",
    "Disk",
    "Utility",
    "Font",
    "Book",
    "Screen",
    "Sharing",
    "Time",
    "Machine",
    "Archive",
    "Bridge",
    "Lightroom",
    "Photoshop",
    "Illustrator",
    "Sketch",
    "Figma",
    "Postman",
    "Insomnia",
    "Sublime",
    "Text",
    "Android",
    "Studio",
    "Unity",
    "Hub",
];

const FILE_WORDS: &[&str] = &[
    "quarterly",
    "report",
    "final",
    "draft",
    "invoice",
    "budget",
    "meeting",
    "notes",
    "summary",
    "project",
    "plan",
    "design",
    "review",
    "presentation",
    "contract",
    "proposal",
    "backup",
    "screenshot",
    "export",
    "data",
    "analysis",
    "results",
    "client",
    "team",
    "roadmap",
    "spec",
    "minutes",
    "agenda",
    "receipt",
    "statement",
    "tax",
    "return",
    "holiday",
    "photos",
    "resume",
    "cover",
    "letter",
    "readme",
    "config",
    "build",
    "release",
    "v2",
    "old",
    "copy",
    "new",
];

const EXTENSIONS: &[&str] = &[
    "pdf", "docx", "xlsx", "pptx", "txt", "md", "csv", "json", "png", "jpeg", "zip", "rs", "swift",
];

const NON_ASCII: &[&str] = &[
    "Résumé",
    "Café",
    "Crème",
    "Brûlée",
    "Façade",
    "Über",
    "Straße",
    "Señor",
    "Zoë",
    "Ångström",
    "नमस्ते",
    "दुनिया",
    "रिपोर्ट",
    "बैठक",
    "हिसाब",
    "会议记录",
    "报告",
    "写真",
    "東京",
    "预算",
    "ノート",
];

fn synthetic_name(generator: &mut Generator) -> String {
    match generator.below(100) {
        // App-like: "Visual Studio Code".
        0..=24 => {
            let words = 1 + generator.below(3);
            (0..words)
                .map(|_| generator.pick(APP_WORDS))
                .collect::<Vec<_>>()
                .join(" ")
        }
        // Document-like: "quarterly-report-2024-final.pdf".
        25..=69 => {
            let separator = generator.pick(&["-", "_", " "]);
            let words = 2 + generator.below(4);
            let mut parts: Vec<String> = (0..words)
                .map(|_| generator.pick(FILE_WORDS).to_string())
                .collect();
            if generator.below(2) == 0 {
                parts.insert(
                    generator.below(parts.len() + 1),
                    (2015 + generator.below(12)).to_string(),
                );
            }
            format!("{}.{}", parts.join(separator), generator.pick(EXTENSIONS))
        }
        // Camera-like: "IMG_4821.jpeg".
        70..=84 => format!(
            "{}_{:04}.{}",
            generator.pick(&["IMG", "DSC", "Screenshot", "VID", "PXL"]),
            generator.below(10_000),
            generator.pick(&["jpeg", "jpg", "png", "heic", "mov"])
        ),
        // Short: "notes.txt".
        85..=96 => format!(
            "{}{}.{}",
            generator.pick(FILE_WORDS),
            generator.below(100),
            generator.pick(EXTENSIONS)
        ),
        // Non-ASCII: accented Latin, Devanagari, CJK.
        _ => format!(
            "{} {} {}.{}",
            generator.pick(NON_ASCII),
            generator.pick(NON_ASCII),
            2015 + generator.below(12),
            generator.pick(EXTENSIONS)
        ),
    }
}

/// Names made from the patterns and words of real ones; see `names/README.md`.
struct RealNames {
    patterns: Vec<&'static str>,
    words: Vec<&'static str>,
    /// The words with a character outside ASCII.
    other_words: Vec<&'static str>,
}

impl RealNames {
    /// Reads a file of `names/`: patterns, an empty line, then words.
    fn read(text: &'static str) -> Self {
        let mut lines = text.lines();
        let patterns = lines.by_ref().take_while(|line| !line.is_empty()).collect();
        let (words, other_words) = lines.partition(|word| word.is_ascii());
        Self {
            patterns,
            words,
            other_words,
        }
    }

    fn name(&self, generator: &mut Generator) -> String {
        let pattern = generator.pick(&self.patterns);
        self.fill(pattern, generator)
    }

    /// `pattern` with a random word or digit in place of each of its marks.
    fn fill(&self, pattern: &str, generator: &mut Generator) -> String {
        let mut name = String::new();
        for character in pattern.chars() {
            match character {
                '#' => name += generator.pick(&["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]),
                '*' => name += generator.pick(&self.words),
                '~' => name += &generator.pick(&self.words).to_uppercase(),
                '^' => {
                    let (first, rest) = generator.pick(&self.words).split_at(1);
                    name += &first.to_uppercase();
                    name += rest;
                }
                '%' => name += generator.pick(&self.other_words),
                _ => name.push(character),
            }
        }
        name
    }
}

/// The names cameras, phones and screenshots give their files, a digit for each #.
const CAMERA: &[&str] = &[
    "IMG_####.JPG",
    "IMG_####.HEIC",
    "IMG_####.jpeg",
    "IMG_####.MOV",
    "DSC#####.JPG",
    "DSC_####.JPG",
    "DSC_####.NEF",
    "P#######.JPG",
    "DJI_####.JPG",
    "GOPR####.MP4",
    "IMG_20######_######.jpg",
    "PXL_20######_#########.jpg",
    "VID_20######_######.mp4",
    "20######_######.jpg",
    "IMG-20######-WA00##.jpg",
    "WhatsApp Image 20##-##-## at ##.##.##.jpeg",
    "Screenshot 20##-##-## ######.png",
    "Screenshot_20######-######.png",
    "Screen Shot 20##-##-## at #.##.## PM.png",
];

/// The extensions of the files people name themselves, one for each hundredth
/// of all files that has it.
const WRITTEN_EXTENSIONS: &[&str] = &[
    "jpg", "jpg", "jpg", "jpg", "jpg", "jpeg", "png", "png", "png", // pictures
    "mp3", "mp3", "mp3", "mp3", "mp3", "mp3", "mp3", "m4a", "m4a", "flac", "wav", // sound
    "pdf", "pdf", "docx", "xlsx", // documents
    "mp4",  // video
];

/// Makes names in the shares of a person's files that `names/README.md` gives.
struct RealMix {
    programs: RealNames,
    written: RealNames,
}

impl RealMix {
    fn new() -> Self {
        Self {
            programs: RealNames::read(include_str!("names/programs.txt")),
            written: RealNames::read(include_str!("names/written.txt")),
        }
    }

    fn name(&self, generator: &mut Generator) -> String {
        match generator.below(100) {
            0..=54 => self.programs.name(generator),
            55..=74 => {
                let pattern = generator.pick(CAMERA);
                self.written.fill(pattern, generator)
            }
            _ => {
                let name = self.written.name(generator);
                format!("{name}.{}", generator.pick(WRITTEN_EXTENSIONS))
            }
        }
    }
}

fn median(durations: &mut [Duration]) -> Duration {
    durations.sort();
    durations[durations.len() / 2]
}

/// The folder the synthetic tree hangs from. Nothing is read from it.
fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\someone")
    } else {
        PathBuf::from("/Users/someone")
    }
}

const FOLDER_WORDS: &[&str] = &[
    "Documents",
    "Downloads",
    "Desktop",
    "Pictures",
    "Music",
    "Projects",
    "src",
    "assets",
    "docs",
    "notes",
    "archive",
    "clients",
    "invoices",
    "photos",
    "2023",
    "2024",
    "2025",
    "work",
    "personal",
    "drafts",
    "exports",
    "backup",
    "old",
    "shared",
    "design",
];

/// A folder tree of [`FOLDERS`] folders under [`home`], each inside a random
/// earlier one, so depths vary from one to a dozen or more.
fn synthetic_folders(generator: &mut Generator) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::with_capacity(FOLDERS);
    for n in 0..FOLDERS {
        let parent = if n < 12 {
            home()
        } else {
            folders[generator.below(n)].clone()
        };
        let name = format!("{} {}", generator.pick(FOLDER_WORDS), generator.below(1000));
        folders.push(parent.join(name));
    }
    folders
}

/// A modification time within the five years before a fixed day.
fn synthetic_time(generator: &mut Generator) -> SystemTime {
    SystemTime::UNIX_EPOCH
        + Duration::from_secs(1_750_000_000 - generator.below(5 * 365 * 86_400) as u64)
}

/// Adds the synthetic tree's folders, then `count` files in random folders,
/// each named by `name`. Calls `at_each_file` after each file with how many
/// have been added.
fn add_tree(
    core: &Core,
    folders: &[PathBuf],
    seed: u64,
    count: usize,
    name: impl Fn(&mut Generator) -> String,
    mut at_each_file: impl FnMut(usize),
) {
    let mut generator = Generator(seed);
    for folder in folders {
        core.add_path(Kind::Folder, folder, synthetic_time(&mut generator));
    }
    for n in 0..count {
        let path = folders[generator.below(folders.len())].join(name(&mut generator));
        core.add_path(Kind::File, &path, synthetic_time(&mut generator));
        at_each_file(n + 1);
    }
}

/// The paths of every third file [`add_tree`] adds with the same arguments and
/// [`synthetic_name`].
fn every_third_file(folders: &[PathBuf], seed: u64, count: usize) -> Vec<PathBuf> {
    let mut generator = Generator(seed);
    for _ in folders {
        synthetic_time(&mut generator);
    }
    let mut paths = Vec::with_capacity(count / 3 + 1);
    for n in 0..count {
        let path = folders[generator.below(folders.len())].join(synthetic_name(&mut generator));
        synthetic_time(&mut generator);
        if n % 3 == 0 {
            paths.push(path);
        }
    }
    paths
}

fn add_apps(core: &Core, generator: &mut Generator) {
    for n in 0..APPS {
        let words = 1 + generator.below(3);
        let name = (0..words)
            .map(|_| generator.pick(APP_WORDS))
            .collect::<Vec<_>>()
            .join(" ");
        core.add(Item {
            kind: Kind::App,
            locator: format!("/Applications/{name} {n}.app"),
            name,
        });
    }
}

const QUERIES: [(&str, &str); 14] = [
    ("one character", "a"),
    ("two characters", "re"),
    ("four characters", "repo"),
    ("full word", "report"),
    ("several words", "quarterly report"),
    ("initials", "vsc"),
    ("non-ASCII", "नमस्ते"),
    ("accented", "resume"),
    ("loose", "qrtrly"),
    ("sentence", "how is the weather in the sydney today"),
    ("no match", "zqxjvw"),
    // Typos, which are searched for again as corrected (ADR 0009).
    ("typo", "safrai"),
    ("typo, words", "vsiual studio"),
    ("typo, files", "quartely report"),
];

/// The Queries timed over the names of [`RealMix`] besides [`QUERIES`]: they
/// find more there than among the other names, or have more to look through.
const REAL_QUERIES: [(&str, &str); 5] = [
    ("extension", "jpg"),
    ("extension begun", ".p"),
    ("whole name", "main.py"),
    ("camera's name", "img_20"),
    ("typo, unknown", "mircosof"),
];

/// The Queries timed with the Quicklinks besides [`QUERIES`].
const QUICKLINK_QUERIES: [(&str, &str); 4] = [
    ("Keyword", "g"),
    ("Keyword, words", "g quarterly report"),
    ("Quicklink's name", "goo"),
    ("typo, Quicklink", "wikipdia"),
];

/// The Quicklinks that come with Ferrolight (ADR 0019).
fn quicklinks() -> Vec<Quicklink> {
    [
        ("Google", "g", "https://www.google.com/search?q={query}"),
        ("DuckDuckGo", "ddg", "https://duckduckgo.com/?q={query}"),
        (
            "YouTube",
            "yt",
            "https://www.youtube.com/results?search_query={query}",
        ),
        (
            "Wikipedia",
            "w",
            "https://en.wikipedia.org/w/index.php?search={query}",
        ),
        ("GitHub", "gh", "https://github.com/search?q={query}"),
        (
            "Google Maps",
            "maps",
            "https://www.google.com/maps/search/?api=1&query={query}",
        ),
    ]
    .map(|(name, keyword, address)| Quicklink {
        name: name.to_string(),
        keyword: Some(keyword.to_string()),
        locator: address.to_string(),
        takes_words: true,
    })
    .into()
}

/// The Queries timed with Keywords besides [`QUERIES`]. Every Keyword starts
/// with "kw", so the second is part of each.
const KEYWORD_QUERIES: [(&str, &str); 3] = [
    ("Keyword, file", "kwzz"),
    ("part of Keywords", "kw"),
    ("typo, Keyword", "kwotess"),
];

/// Gives a Keyword to every app and to [`KEYWORD_FILES`] files, far more than a
/// person sets. Returns how many Items.
fn give_keywords(core: &Core) -> usize {
    let mut items = core.search_in("", Some(Scope::Apps), APPS);
    items.extend(core.search_in("report", Some(Scope::Files), KEYWORD_FILES));
    let letter = |n: usize| char::from(b'a' + (n % 26) as u8);
    let keywords = items.iter().enumerate().map(|(n, item)| Keyword {
        kind: item.kind,
        locator: item.locator.clone(),
        keyword: match items.len() - n {
            1 => "kwzz".to_string(),
            2 => "kwotes".to_string(),
            _ => format!("kw{}{}{}", letter(n), letter(n / 26), letter(n / 676)),
        },
    });
    core.set_keywords(keywords.collect());
    items.len()
}

/// Learns about [`LEARNED`] Items: apps found by the app words, and files
/// among `files`, each picked for the first letters of its name. Returns how
/// many apps and files.
fn learn(core: &Core, files: &[PathBuf]) -> (usize, usize) {
    let now = SystemTime::now();
    let at = |n: usize| now - Duration::from_secs(60 * (LEARNED - n) as u64);
    let mut apps = Vec::new();
    for word in APP_WORDS {
        for result in core.search(word, LIMIT) {
            if result.kind == Kind::App
                && apps.len() < LEARNED_APPS
                && !apps.contains(&result.locator)
            {
                apps.push(result.locator);
            }
        }
    }
    for (n, locator) in apps.iter().enumerate() {
        core.record_pick(
            &APP_WORDS[n % APP_WORDS.len()][..2],
            Kind::App,
            locator,
            at(n),
        )
        .unwrap();
    }
    let files: Vec<&PathBuf> = files.iter().take(LEARNED - apps.len()).collect();
    for (n, path) in files.iter().enumerate() {
        let name = path.file_name().unwrap().to_str().unwrap();
        let query: String = name.chars().take(3).collect();
        core.record_pick(
            &query,
            Kind::File,
            path.to_str().unwrap(),
            at(apps.len() + n),
        )
        .unwrap();
    }
    (apps.len(), files.len())
}

/// The Queries timed within a Scope: a word, and nothing typed, which lists
/// the Scope's Items and so reads every name.
const SCOPED: [(&str, &str, Scope); 4] = [
    ("documents", "report", Scope::FileType(FileType::Document)),
    ("folders", "notes", Scope::Folders),
    ("images, none", "", Scope::FileType(FileType::Image)),
    ("files, none", "", Scope::Files),
];

/// A Query to time: its label, its text and the Scope it is typed in, if any.
type Timed<'a> = (&'a str, &'a str, Option<Scope>);

/// Runs every Query in turn, untimed, for at least [`WARM_UP`].
fn warm_up(core: &Core, queries: &[Timed]) {
    let started = Instant::now();
    while started.elapsed() < WARM_UP {
        for &(_, query, scope) in queries {
            core.search_correcting(query, scope, LIMIT);
        }
    }
}

/// FNV-1a, 64-bit: a fixed hash, so a fingerprint is the same on every
/// machine and with every Rust version.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

/// A fingerprint of everything a search found, in order: each Result's Kind,
/// locator, Tier and why it is there, and the Correction. A file's locator is
/// taken from below [`home`], with `/` between folders, so it is the same on
/// every operating system.
fn fingerprint(corrected: &Corrected) -> u64 {
    let home = home().display().to_string();
    let mut text = format!("{:?}\n", corrected.correction);
    for result in &corrected.results {
        let locator = result
            .locator
            .strip_prefix(&home)
            .unwrap_or(&result.locator)
            .replace('\\', "/");
        // Said only of what is first for its Keyword, so what was recorded
        // before there were any still tells whether Results changed.
        let why = format!("{:?}", result.why).replace(", by_keyword: false", "");
        text += &format!("{:?} {locator} {:?} {why}\n", result.kind, result.tier);
    }
    fnv1a(&text)
}

/// The fingerprint of each table's Results, one per Query, as the gate found
/// them when it was last changed. Run the gate to print the ones it finds.
const RESULTS: [(&str, &[u64]); 8] = [
    (
        "Query",
        &[
            0x0681DF4AF9F77B5D,
            0x5BF6182F6F8C43EB,
            0xE8B5D9DA25062C61,
            0xE8B5D9DA25062C61,
            0x8E85F00835845BB5,
            0xC751A8E921CDEA9D,
            0x7AE686F3C2722200,
            0x0D680A599DE4AF04,
            0xFBABF62C01553AC9,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0xEFC24181C85EFF5B,
            0x33546AD8481114A3,
            0x8DD83E7D89183A8E,
        ],
    ),
    (
        "Scope",
        &[
            0xE010B21A12CE9C27,
            0x483190D297682536,
            0xBD926D08319EF77D,
            0xA39462232BF9C957,
        ],
    ),
    (
        "with learning",
        &[
            0xEB757EEBC8CA9073,
            0xC312E3ADCB230627,
            0xBFA37CC09A74FB9C,
            0xBFA37CC09A74FB9C,
            0x173F807B94E52E59,
            0xC751A8E921CDEA9D,
            0xE15F856B9F163257,
            0xE1F0DA4446F8EDCA,
            0x0897D65D8DF06474,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0xC6DE24A3748D9F17,
            0x33546AD8481114A3,
            0x5202665FD6C6B4A3,
        ],
    ),
    (
        "after churn",
        &[
            0xDC2BB4FFAA3F6E12,
            0x317DC87AACE62D44,
            0x58AA0AFE0193067A,
            0x58AA0AFE0193067A,
            0xBB839F480FDB151C,
            0xFE559C1688715B63,
            0x541D698CB4420CDD,
            0xAEED12521E06BDAF,
            0x704192B1799DDF7E,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0x0B037C2E1FBF62DC,
            0x33546AD8481114A3,
            0xD2E9BD4BFD3715CC,
        ],
    ),
    (
        "Quicklinks",
        &[
            0xDC2BB4FFAA3F6E12,
            0x317DC87AACE62D44,
            0x58AA0AFE0193067A,
            0x58AA0AFE0193067A,
            0xBB839F480FDB151C,
            0xFE559C1688715B63,
            0x541D698CB4420CDD,
            0xAEED12521E06BDAF,
            0x704192B1799DDF7E,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0x0B037C2E1FBF62DC,
            0x33546AD8481114A3,
            0xD2E9BD4BFD3715CC,
            0x8C075A6A5273FEB5,
            0x3C9A3158DBB5B2E1,
            0x65E23A027C67E9F5,
            0x7F0197F12426FF63,
        ],
    ),
    (
        "Keywords",
        &[
            0xDC2BB4FFAA3F6E12,
            0x317DC87AACE62D44,
            0x58AA0AFE0193067A,
            0x58AA0AFE0193067A,
            0xBB839F480FDB151C,
            0xFE559C1688715B63,
            0x541D698CB4420CDD,
            0xAEED12521E06BDAF,
            0x704192B1799DDF7E,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0x0B037C2E1FBF62DC,
            0x33546AD8481114A3,
            0xD2E9BD4BFD3715CC,
            0xAABB2361E983A25F,
            0xE137E1DABBA22FD2,
            0xF402DE016FCA5C1C,
        ],
    ),
    (
        "real names",
        &[
            0xEAB3AB92CD818BDC,
            0xBF39655DA6F4EB43,
            0x8DF1CF944A027078,
            0x8DF1CF944A027078,
            0x33546AD8481114A3,
            0x7408F9BD3FAE5E23,
            0x33546AD8481114A3,
            0x71ED8614B5DCAEA1,
            0x3F1EF74DFBDFFD7D,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0xE68E067E780DAE3F,
            0x33546AD8481114A3,
            0x33546AD8481114A3,
            0x907A06F3A9BAA5BD,
            0xEAF01AC92A9871E5,
            0xC3853EA5B7534130,
            0x1A1BE0BC3AF0FE90,
            0x89D8FAAA7F36B726,
        ],
    ),
    (
        "real, Scope",
        &[
            0x338C4B463C269A17,
            0xDB3081DFF6CA16BC,
            0xD5C5875F61749267,
            0xBCE7681E6BBB087E,
        ],
    ),
];

/// A table's name, and each of its Queries' label and fingerprint.
type Found = (&'static str, Vec<(String, u64)>);

/// The fingerprints the gate finds, compared with [`RESULTS`] at the end.
static FOUND: Mutex<Vec<Found>> = Mutex::new(Vec::new());

/// Times every Query in `queries`, prints a table headed `heading`, records
/// a fingerprint of each Query's Results under `table`, and returns the
/// Queries over budget.
fn time_table(core: &Core, table: &'static str, heading: &str, queries: &[Timed]) -> Vec<String> {
    warm_up(core, queries);
    let mut durations = vec![Vec::with_capacity(RUNS); queries.len()];
    let mut found = vec![0; queries.len()];
    let mut fingerprints = vec![0; queries.len()];
    for _ in 0..RUNS {
        for (n, &(_, query, scope)) in queries.iter().enumerate() {
            let started = Instant::now();
            let corrected = core.search_correcting(query, scope, LIMIT);
            durations[n].push(started.elapsed());
            found[n] = corrected.results.len();
            fingerprints[n] = fingerprint(&corrected);
        }
    }
    let labels = queries.iter().map(|&(label, _, _)| label.to_string());
    FOUND
        .lock()
        .unwrap()
        .push((table, labels.zip(fingerprints).collect()));
    println!(
        "{heading:<16} {:<40} {:>8} {:>10} {:>10}",
        "text", "Results", "median", "worst"
    );
    let mut slow = Vec::new();
    for (n, &(label, query, _)) in queries.iter().enumerate() {
        let worst = *durations[n].iter().max().unwrap();
        let median = median(&mut durations[n]);
        SLOWEST_MEDIAN_NS.fetch_max(median.as_nanos() as u64, Ordering::Relaxed);
        SLOWEST_RUN_NS.fetch_max(worst.as_nanos() as u64, Ordering::Relaxed);
        let found = found[n];
        println!("{label:<16} {query:<40} {found:>8} {median:>10.2?} {worst:>10.2?}");
        if median >= BUDGET {
            slow.push(format!("{label} ({query:?}): {median:.2?}"));
        }
    }
    slow
}

/// Times every Query in [`QUERIES`], with no Scope, as the table `table`.
fn time_queries(core: &Core, table: &'static str) -> Vec<String> {
    time_table(
        core,
        table,
        "Query",
        &QUERIES.map(|(label, query)| (label, query, None)),
    )
}

/// Times every Query in [`SCOPED`], as the table `table`.
fn time_scoped_queries(core: &Core, table: &'static str) -> Vec<String> {
    time_table(
        core,
        table,
        "Scope",
        &SCOPED.map(|(label, query, scope)| (label, query, Some(scope))),
    )
}

fn live_bytes() -> isize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

/// Builds an index of [`FILES`] files named by [`RealMix`] in `folders`, and
/// times every Query over it. Returns the Queries over budget and the bytes of
/// memory the index takes per file.
fn time_real_names(folders: &[PathBuf]) -> (Vec<String>, f64) {
    let bytes_at_start = live_bytes();
    let core = Core::new();
    let mix = RealMix::new();
    let characters = std::cell::Cell::new(0);
    let name = |generator: &mut Generator| {
        let name = mix.name(generator);
        characters.set(characters.get() + name.chars().count());
        name
    };
    add_tree(&core, folders, 0x2EA1, FILES, name, |_| {});
    add_apps(&core, &mut Generator(0xA995));
    let bytes_per_file = (live_bytes() - bytes_at_start) as f64 / FILES as f64;
    println!(
        "real names: {} files, {:.1} characters a name on average, {bytes_per_file:.1} bytes per file",
        core.index_status().files,
        characters.get() as f64 / FILES as f64,
    );
    let queries: Vec<Timed> = QUERIES
        .iter()
        .chain(&REAL_QUERIES)
        .map(|&(label, query)| (label, query, None))
        .collect();
    let mut slow = time_table(&core, "real names", "real names", &queries);
    slow.extend(time_scoped_queries(&core, "real, Scope"));
    (slow, bytes_per_file)
}

#[test]
#[ignore = "slow; run in release mode by CI as the speed gate"]
fn a_query_over_one_million_file_names_is_answered_in_under_ten_milliseconds() {
    let mut generator = Generator(0x5EED_F00D);
    let folders = synthetic_folders(&mut generator);
    let depths: Vec<usize> = folders
        .iter()
        .map(|folder| folder.strip_prefix(home()).unwrap().components().count())
        .collect();
    println!(
        "{FILES} files in {FOLDERS} folders (depth 1 to {}, average {:.1}), and {APPS} apps",
        depths.iter().max().unwrap(),
        depths.iter().sum::<usize>() as f64 / FOLDERS as f64,
    );

    let bytes_at_start = live_bytes();
    let core = Core::new();
    let mut bytes_at_half = 0;
    let started = Instant::now();
    add_tree(&core, &folders, 0xF11E5, FILES, synthetic_name, |added| {
        if added == FILES / 2 {
            bytes_at_half = live_bytes() - bytes_at_start;
        }
    });
    add_apps(&core, &mut generator);
    let build = started.elapsed();
    let bytes_of_core = live_bytes() - bytes_at_start;
    let status = core.index_status();
    println!(
        "index build: {build:.2?}; the index holds {} files and {} folders",
        status.files, status.folders
    );
    let per_file = |bytes: isize, files: usize| bytes as f64 / files as f64;
    println!(
        "memory: {:.1} bytes per file with {FILES} files ({:.0} MB); {:.1} bytes per file with {} files ({:.0} MB)",
        per_file(bytes_of_core, FILES),
        bytes_of_core as f64 / 1e6,
        per_file(bytes_at_half, FILES / 2),
        FILES / 2,
        bytes_at_half as f64 / 1e6,
    );

    let mut slow = time_queries(&core, "Query");
    slow.extend(time_scoped_queries(&core, "Scope"));

    // Learning: as much as is ever kept, about files that churn removes next.
    let removed = every_third_file(&folders, 0xF11E5, FILES);
    let started = Instant::now();
    let (apps, files) = learn(&core, &removed);
    println!(
        "learned about {apps} apps and {files} files in {:.2?}",
        started.elapsed()
    );
    slow.extend(
        time_queries(&core, "with learning")
            .into_iter()
            .map(|q| format!("with learning: {q}")),
    );
    let started = Instant::now();
    let frequent = core.search("", LIMIT).len();
    println!(
        "nothing typed: {frequent} Items opened most, in {:.2?}",
        started.elapsed()
    );

    // Churn: remove a third of the files, add as many new ones, and time again.
    let started = Instant::now();
    for path in &removed {
        core.remove_path(path);
    }
    let mut generator = Generator(0xC4A2);
    for _ in 0..removed.len() {
        let path = folders[generator.below(folders.len())].join(synthetic_name(&mut generator));
        core.add_path(Kind::File, &path, synthetic_time(&mut generator));
    }
    let churn = started.elapsed();
    let count = removed.len();
    drop(removed);
    let status = core.index_status();
    println!(
        "churn: removed and added {count} files in {churn:.2?}; the index holds {} files, using {:.1} bytes per file",
        status.files,
        per_file(live_bytes() - bytes_at_start, status.files),
    );
    slow.extend(
        time_queries(&core, "after churn")
            .into_iter()
            .map(|q| format!("after churn: {q}")),
    );
    // Last, as the tables above were recorded without them.
    core.replace_quicklinks(quicklinks());
    let queries: Vec<Timed> = QUERIES
        .iter()
        .chain(&QUICKLINK_QUERIES)
        .map(|&(label, query)| (label, query, None))
        .collect();
    let slow_quicklinks = time_table(&core, "Quicklinks", "with Quicklinks", &queries);
    slow.extend(
        slow_quicklinks
            .into_iter()
            .map(|q| format!("with Quicklinks: {q}")),
    );
    let keywords = give_keywords(&core);
    let queries: Vec<Timed> = QUERIES
        .iter()
        .chain(&KEYWORD_QUERIES)
        .map(|&(label, query)| (label, query, None))
        .collect();
    println!("{keywords} apps and files with a Keyword");
    let slow_keywords = time_table(&core, "Keywords", "with Keywords", &queries);
    slow.extend(
        slow_keywords
            .into_iter()
            .map(|q| format!("with Keywords: {q}")),
    );
    let started = Instant::now();
    let frequent = core.search("", LIMIT).len();
    println!(
        "nothing typed after churn: {frequent} Items opened most, in {:.2?}",
        started.elapsed()
    );

    drop(core);
    let (slow_real, real_bytes_per_file) = time_real_names(&folders);
    slow.extend(slow_real.into_iter().map(|q| format!("real names: {q}")));

    // Read by scripts/measure-macos.sh for docs/PERFORMANCE.md.
    let milliseconds = |ns: &AtomicU64| ns.load(Ordering::Relaxed) as f64 / 1e6;
    println!("measure: speed_gate.files={FILES}");
    println!(
        "measure: speed_gate.slowest_median_ms={:.3}",
        milliseconds(&SLOWEST_MEDIAN_NS)
    );
    println!(
        "measure: speed_gate.slowest_run_ms={:.3}",
        milliseconds(&SLOWEST_RUN_NS)
    );
    println!(
        "measure: speed_gate.bytes_per_file={:.1}",
        per_file(bytes_of_core, FILES)
    );

    let found = FOUND.lock().unwrap();
    for (table, fingerprints) in found.iter() {
        let hex: Vec<String> = fingerprints
            .iter()
            .map(|(_, fingerprint)| format!("0x{fingerprint:016X}"))
            .collect();
        println!("results: {table:<14} [{}]", hex.join(", "));
    }
    let changed: Vec<String> = found
        .iter()
        .zip(RESULTS)
        .flat_map(|((table, fingerprints), (expected_table, expected))| {
            assert_eq!(
                table, &expected_table,
                "the tables are timed in the order RESULTS lists"
            );
            fingerprints
                .iter()
                .enumerate()
                .filter(move |&(n, (_, found))| expected.get(n) != Some(found))
                .map(move |(_, (label, _))| format!("{table}: {label}"))
        })
        .collect();
    assert!(
        changed.is_empty(),
        "Results differ from those recorded in RESULTS: {changed:?}"
    );
    assert!(
        slow.is_empty(),
        "Queries over the {BUDGET:?} budget: {slow:?}"
    );
    assert!(
        per_file(bytes_of_core, FILES).max(real_bytes_per_file) <= MEMORY_PER_FILE as f64,
        "the index takes more than {MEMORY_PER_FILE} bytes per file"
    );
}
