//! The speed gate: the core answers a Query over one million names in under 10 ms.
//!
//! Ignored by plain `cargo test`; CI runs it in release mode with
//! `cargo test --release -p ferrolight-core --test speed_gate -- --ignored --nocapture`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};

use ferrolight_core::{Core, Item, Kind};

const ITEMS: usize = 1_000_000;
const RUNS: usize = 15;
const LIMIT: usize = 50;
const BUDGET: Duration = Duration::from_millis(10);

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

fn median(mut durations: Vec<Duration>) -> Duration {
    durations.sort();
    durations[durations.len() / 2]
}

#[test]
#[ignore = "slow; run in release mode by CI as the speed gate"]
fn a_query_over_one_million_names_is_answered_in_under_ten_milliseconds() {
    let bytes_at_start = LIVE_BYTES.load(Ordering::Relaxed);
    let mut generator = Generator(0x5EED_F00D);
    let items: Vec<Item> = (0..ITEMS)
        .map(|_| Item {
            kind: Kind::App,
            name: synthetic_name(&mut generator),
            locator: String::new(),
        })
        .collect();
    let total_chars: usize = items.iter().map(|item| item.name.chars().count()).sum();
    let non_ascii = items.iter().filter(|item| !item.name.is_ascii()).count();
    println!(
        "{ITEMS} names, average {:.1} characters, {:.1}% non-ASCII",
        total_chars as f64 / ITEMS as f64,
        100.0 * non_ascii as f64 / ITEMS as f64
    );

    let bytes_of_items = LIVE_BYTES.load(Ordering::Relaxed) - bytes_at_start;
    let started = Instant::now();
    let mut core = Core::new();
    for item in items {
        core.add(item);
    }
    let build = started.elapsed();
    let bytes_of_core = LIVE_BYTES.load(Ordering::Relaxed) - bytes_at_start;
    let per_item = |bytes: isize| bytes as f64 / ITEMS as f64;
    println!("index build: {build:.2?}");
    println!(
        "memory per Item: {:.1} bytes in the Core, of which {:.1} are the Item and its name",
        per_item(bytes_of_core),
        per_item(bytes_of_items)
    );

    let queries = [
        ("one character", "a"),
        ("two characters", "re"),
        ("four characters", "repo"),
        ("full word", "report"),
        ("several words", "quarterly report"),
        ("initials", "vsc"),
        ("non-ASCII", "नमस्ते"),
        ("accented", "resume"),
        ("loose", "qrtrly"),
        ("no match", "zqxjvw"),
    ];

    println!(
        "{:<16} {:<18} {:>8} {:>10} {:>10}",
        "Query", "text", "Results", "median", "worst"
    );
    let mut slow = Vec::new();
    for (label, query) in queries {
        let mut durations = Vec::with_capacity(RUNS);
        let mut found = 0;
        for _ in 0..RUNS {
            let started = Instant::now();
            let results = core.search(query, LIMIT);
            durations.push(started.elapsed());
            found = results.len();
        }
        let worst = *durations.iter().max().unwrap();
        let median = median(durations);
        println!("{label:<16} {query:<18} {found:>8} {median:>10.2?} {worst:>10.2?}");
        if median >= BUDGET {
            slow.push(format!("{label} ({query:?}): {median:.2?}"));
        }
    }

    assert!(
        slow.is_empty(),
        "Queries over the {BUDGET:?} budget: {slow:?}"
    );
}
