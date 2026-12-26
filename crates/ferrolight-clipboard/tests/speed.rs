//! The speed gate for the clipboard history: a full history of 5,000 mixed
//! entries must open in under 300 ms, answer a one-word and a three-word Query
//! in under 5 ms and record an entry in under 10 ms, each at the median. The
//! largest text and image it keeps must be read back for the Preview in under
//! 16 ms and 100 ms, and the parts of the largest code be found in under 50 ms.
//!
//! Ignored by plain `cargo test`; CI runs it in release mode with
//! `cargo test --release -p ferrolight-clipboard --test speed -- --ignored --nocapture`.

mod support;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ferrolight_clipboard::{
    limits, ClipboardStore, Content, Copied, ImageFormat, Recorded, Settings,
};
use support::{app, at, TempFolder, KEY};

const ENTRIES: u64 = 5_000;
const OPEN_BUDGET: Duration = Duration::from_millis(300);
const SEARCH_BUDGET: Duration = Duration::from_millis(5);
const RECORD_BUDGET: Duration = Duration::from_millis(10);
const READ_TEXT_BUDGET: Duration = Duration::from_millis(16);
const READ_IMAGE_BUDGET: Duration = Duration::from_millis(100);
const CODE_BUDGET: Duration = Duration::from_millis(50);
const READS: usize = 21;
const OPENS: usize = 7;
const SEARCHES: usize = 51;
const RECORDS: u64 = 101;
/// How many entries a search asks for, about what the panel shows.
const LIMIT: usize = 50;

const WORDS: &[&str] = &[
    "the",
    "of",
    "and",
    "to",
    "in",
    "is",
    "for",
    "on",
    "with",
    "as",
    "at",
    "by",
    "from",
    "this",
    "that",
    "it",
    "be",
    "are",
    "was",
    "will",
    "can",
    "an",
    "or",
    "not",
    "we",
    "you",
    "your",
    "our",
    "please",
    "thanks",
    "meeting",
    "project",
    "report",
    "budget",
    "draft",
    "review",
    "update",
    "invoice",
    "payment",
    "order",
    "account",
    "address",
    "phone",
    "email",
    "link",
    "file",
    "folder",
    "document",
    "notes",
    "summary",
    "agenda",
    "deadline",
    "schedule",
    "team",
    "client",
    "design",
    "release",
    "build",
    "test",
    "error",
    "warning",
    "function",
    "return",
    "value",
    "string",
    "number",
    "server",
    "database",
    "query",
    "config",
    "version",
    "branch",
    "commit",
    "deploy",
    "issue",
    "ticket",
    "customer",
    "product",
    "price",
    "total",
    "amount",
    "date",
    "time",
    "monday",
    "friday",
    "morning",
    "afternoon",
    "tomorrow",
    "office",
    "home",
    "travel",
    "flight",
    "hotel",
    "booking",
    "reference",
    "receipt",
    "contract",
    "signature",
    "approval",
    "quarterly",
    "results",
    "forecast",
    "revenue",
    "growth",
    "market",
    "strategy",
    "roadmap",
    "café",
    "naïve",
    "résumé",
    "Zürich",
    "São",
    "Paulo",
    "München",
    "Ålesund",
    "Kraków",
    "Øresund",
];

const APPS: &[(&str, &str)] = &[
    ("com.apple.Safari", "Safari"),
    ("com.apple.mail", "Mail"),
    ("com.apple.Notes", "Notes"),
    ("com.microsoft.VSCode", "Visual Studio Code"),
    ("com.apple.Terminal", "Terminal"),
    ("com.tinyspeck.slackmacgap", "Slack"),
    ("com.apple.finder", "Finder"),
    ("com.google.Chrome", "Google Chrome"),
];

/// A small random number generator, so every run fills the same history.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn between(&mut self, low: u64, high: u64) -> u64 {
        low + self.below(high - low + 1)
    }

    /// Text of about `length` bytes, made of words, with a line break now and then.
    fn text(&mut self, length: u64) -> String {
        let mut text = String::new();
        while (text.len() as u64) < length {
            if !text.is_empty() {
                text.push(if self.below(12) == 0 { '\n' } else { ' ' });
            }
            if self.below(10) == 0 {
                text.push_str(&format!("{:x}", self.next() % 0xFF_FFFF));
            } else {
                text.push_str(WORDS[self.below(WORDS.len() as u64) as usize]);
            }
        }
        text
    }

    /// The length of a typical copied text: mostly short, some paragraphs, a few
    /// long documents or pieces of code.
    fn text_length(&mut self) -> u64 {
        match self.below(10) {
            0..=5 => self.between(5, 80),
            6..=8 => self.between(80, 1_000),
            _ => self.between(1_000, 20_000),
        }
    }

    fn bytes(&mut self, length: u64) -> Vec<u8> {
        (0..length).map(|_| self.next() as u8).collect()
    }
}

/// The `n`th entry of the history.
fn entry(random: &mut Random, n: u64) -> Copied {
    let content = match n % 100 {
        0 => {
            let length = random.between(16_000, 64_000);
            Content::Image {
                bytes: random.bytes(length),
                format: ImageFormat::Png,
                dimensions: None,
            }
        }
        1..=4 => Content::Files(
            (0..random.between(1, 5))
                .map(|_| {
                    PathBuf::from(format!(
                        "/Users/ana/{}/{} {}.pdf",
                        random.text(6),
                        random.text(10),
                        n
                    ))
                })
                .collect(),
        ),
        5..=14 => {
            let length = random.between(100, 2_000);
            let plain = format!("{} {n}", random.text(length));
            Content::RichText {
                html: Some(format!("<html><body><p>{plain}</p></body></html>").into_bytes()),
                rtf: Some(format!("{{\\rtf1\\ansi {plain}}}").into_bytes()),
                plain,
            }
        }
        _ => {
            let length = random.text_length();
            Content::Text(format!("{} {n}", random.text(length)))
        }
    };
    let (identifier, name) = APPS[random.below(APPS.len() as u64) as usize];
    Copied::new(content).with_source_app(app(identifier, name))
}

fn open(folder: &TempFolder) -> ClipboardStore {
    ClipboardStore::open(folder.path(), KEY, Settings::default()).unwrap()
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn row(measure: &str, times: Vec<Duration>, budget: Duration, slow: &mut Vec<String>) {
    let slowest = *times.iter().max().unwrap();
    let median = median(times);
    println!(
        "{measure:<48} {:>10} {:>10} {:>10}",
        format!("{median:.2?}"),
        format!("{slowest:.2?}"),
        format!("{budget:.0?}")
    );
    if median >= budget {
        slow.push(format!("{measure}: {median:?}"));
    }
}

#[test]
#[ignore = "a release-mode measurement; run by CI"]
fn a_full_history_opens_searches_and_records_within_budget() {
    let folder = TempFolder::new("speed");
    let mut random = Random(0x9E37_79B9_7F4A_7C15);

    let filling = Instant::now();
    {
        let store = open(&folder);
        for n in 0..ENTRIES {
            store.record(entry(&mut random, n), at(n)).unwrap();
        }
        assert_eq!(store.search("", 10_000).len(), ENTRIES as usize);
    }
    let filled = filling.elapsed();
    let bytes: u64 = fs::read_dir(folder.path())
        .unwrap()
        .map(|file| file.unwrap().metadata().unwrap().len())
        .sum();
    println!(
        "filled {ENTRIES} entries in {filled:.2?}; {:.1} MB on disk",
        bytes as f64 / 1e6
    );
    println!(
        "{:<48} {:>10} {:>10} {:>10}",
        "measure", "median", "slowest", "budget"
    );

    let mut slow = Vec::new();
    let opens = (0..OPENS)
        .map(|_| {
            let start = Instant::now();
            let store = open(&folder);
            let elapsed = start.elapsed();
            drop(store);
            elapsed
        })
        .collect();
    row("open a full store", opens, OPEN_BUDGET, &mut slow);

    let store = open(&folder);
    // Queries that match nothing are the slowest: they look at every entry.
    for query in [
        "invoice",
        "zebrafish",
        "quarterly invoice draft",
        "invoice draft zebrafish",
        "café résumé zürich",
        "",
    ] {
        let mut found = 0;
        let times = (0..SEARCHES)
            .map(|_| {
                let start = Instant::now();
                found = store.search(query, LIMIT).len();
                start.elapsed()
            })
            .collect();
        row(
            &format!("search {query:?} ({found} found)"),
            times,
            SEARCH_BUDGET,
            &mut slow,
        );
    }

    let records = (0..RECORDS)
        .map(|n| {
            let copied = entry(&mut random, ENTRIES + n);
            let start = Instant::now();
            store.record(copied, at(ENTRIES + n)).unwrap();
            start.elapsed()
        })
        .collect();
    row(
        "record one entry into a full store",
        records,
        RECORD_BUDGET,
        &mut slow,
    );

    let text = "a line of a very long note\n".repeat(limits::MAX_TEXT_BYTES / 27);
    let mut image = vec![0; limits::MAX_IMAGE_BYTES];
    image.fill_with(|| random.next() as u8);
    for (what, content, budget) in [
        (
            "read the largest text",
            Content::Text(text),
            READ_TEXT_BUDGET,
        ),
        (
            "read the largest image",
            Content::Image {
                bytes: image,
                format: ImageFormat::Png,
                dimensions: None,
            },
            READ_IMAGE_BUDGET,
        ),
    ] {
        let copied = Copied {
            content,
            ..Copied::text(String::new())
        };
        let Recorded::Added(id) = store.record(copied, at(ENTRIES + RECORDS)).unwrap() else {
            panic!("the largest entry was not kept");
        };
        let reads = (0..READS)
            .map(|_| {
                let start = Instant::now();
                assert!(store.get(id).unwrap().is_some());
                start.elapsed()
            })
            .collect();
        row(what, reads, budget, &mut slow);
    }

    let line = "    let total = items.map(\"price\", 12); // of each\n";
    let code = line.repeat(limits::MAX_TEXT_BYTES / line.len());
    let finds = (0..READS)
        .map(|_| {
            let start = Instant::now();
            assert!(!ferrolight_core::code_parts(&code, None).is_empty());
            start.elapsed()
        })
        .collect();
    row(
        "find the parts of the largest code",
        finds,
        CODE_BUDGET,
        &mut slow,
    );

    assert!(slow.is_empty(), "over budget at the median: {slow:?}");
}
