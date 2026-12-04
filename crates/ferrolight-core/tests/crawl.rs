//! A measurement, not a gate: how long reading a real folder tree takes.
//!
//! Builds a tree of about 200,000 files in 20,000 folders on the disk the tests
//! run on, then prints how long indexing it takes from scratch (twice: just after
//! it was written, and again with it in the file system's cache), bringing the
//! index in line when nothing changed, saving and loading the index, the saved
//! file's size and the memory the index takes per file. Only a generous bound is
//! checked. Ignored by plain `cargo test`; CI runs it in release mode with
//! `cargo test --release -p ferrolight-core --test crawl -- --ignored --nocapture`.

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};

use ferrolight_core::{Core, IndexState};
use rayon::prelude::*;
use support::TempFolder;

const FOLDERS: usize = 20_000;
const FILES: usize = 200_000;
/// Far beyond what any of it should take; only a sign that something is broken.
const SANITY: Duration = Duration::from_secs(300);

/// Counts live heap bytes so the measurement can report memory per file.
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

/// SplitMix64: a small fixed-seed generator, so every run builds the same tree.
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
}

const WORDS: &[&str] = &[
    "report", "notes", "draft", "invoice", "photo", "budget", "plan", "design", "data", "backup",
    "export", "summary", "project", "client", "review",
];
const EXTENSIONS: &[&str] = &["pdf", "txt", "md", "jpeg", "png", "docx", "xlsx", "rs"];

/// Writes the synthetic tree under `root`: folders each inside a random earlier
/// one, and empty files spread over them.
fn write_tree(root: &std::path::Path) {
    let mut generator = Generator(0xC0FFEE);
    let mut folders: Vec<PathBuf> = Vec::with_capacity(FOLDERS);
    for n in 0..FOLDERS {
        let parent = if n < 20 {
            root.to_path_buf()
        } else {
            folders[generator.below(n)].clone()
        };
        folders.push(parent.join(format!("{} {n}", WORDS[generator.below(WORDS.len())])));
    }
    for folder in &folders {
        fs::create_dir_all(folder).unwrap();
    }
    let files: Vec<PathBuf> = (0..FILES)
        .map(|n| {
            folders[generator.below(FOLDERS)].join(format!(
                "{} {n}.{}",
                WORDS[generator.below(WORDS.len())],
                EXTENSIONS[generator.below(EXTENSIONS.len())]
            ))
        })
        .collect();
    files
        .par_iter()
        .for_each(|file| fs::write(file, b"").unwrap());
}

/// Indexes `root` from scratch and waits until the whole of it has been read.
fn index_from_scratch(root: &std::path::Path, data: &std::path::Path) -> (Core, Duration) {
    let started = Instant::now();
    let core = Core::new();
    core.index_folder(root, Some(data)).unwrap();
    println!("  index_folder returned after {:.2?}", started.elapsed());
    let mut first_found = None;
    loop {
        let status = core.index_status();
        if first_found.is_none() && status.files > 0 {
            first_found = Some(started.elapsed());
        }
        if status.state != IndexState::Scanning {
            break;
        }
        assert!(started.elapsed() < SANITY, "reading the tree took too long");
        std::thread::sleep(Duration::from_millis(1));
    }
    let done = started.elapsed();
    println!(
        "  first files searchable after {:.2?}",
        first_found.unwrap_or(done)
    );
    (core, done)
}

fn live_bytes() -> isize {
    LIVE_BYTES.load(Ordering::Relaxed)
}

#[test]
#[ignore = "slow; writes 200,000 files; run in release mode by CI as a measurement"]
fn reading_a_tree_of_two_hundred_thousand_files() {
    let tree = TempFolder::new("crawl");
    let data = TempFolder::new("crawl-data");
    let root = tree.at("home");
    fs::create_dir_all(&root).unwrap();
    let started = Instant::now();
    write_tree(&root);
    println!(
        "wrote {FILES} files in {FOLDERS} folders in {:.2?}",
        started.elapsed()
    );

    let bytes_before = live_bytes();
    let (core, first) = index_from_scratch(&root, data.path());
    let bytes_of_index = live_bytes() - bytes_before;
    let status = core.index_status();
    println!(
        "first index from scratch (just written), until watching: {first:.2?}; {} files, {} folders, state {:?}",
        status.files, status.folders, status.state
    );
    assert_eq!((status.files, status.folders), (FILES, FOLDERS));
    println!(
        "memory: {:.1} bytes per file, everything the Core and its watcher hold, the watcher's own record of each folder included ({:.1} MB)",
        bytes_of_index as f64 / FILES as f64,
        bytes_of_index as f64 / 1e6
    );

    // The first reconcile also waits for whatever changes the watcher reports
    // meanwhile (some systems report the writing of the tree late); the ones
    // after it show the reconcile alone.
    let mut unchanged = Duration::ZERO;
    for n in 1..=3 {
        let started = Instant::now();
        core.reconcile();
        unchanged = started.elapsed();
        println!("reconcile when nothing changed, {n} of 3: {unchanged:.2?}");
    }

    let started = Instant::now();
    core.save_index().unwrap();
    let save = started.elapsed();
    let size = fs::read_dir(data.path())
        .unwrap()
        .map(|entry| entry.unwrap().metadata().unwrap().len())
        .sum::<u64>();
    println!(
        "save: {save:.2?}; saved file {:.1} MB, {:.1} bytes per file",
        size as f64 / 1e6,
        size as f64 / FILES as f64
    );
    drop(core);

    let empty = TempFolder::new("crawl-nodata");
    let (core, warm) = index_from_scratch(&root, empty.path());
    println!("second index from scratch (warm cache), until watching: {warm:.2?}");
    drop(core);

    let started = Instant::now();
    let core = Core::new();
    core.index_folder(&root, Some(data.path())).unwrap();
    let load = started.elapsed();
    let status = core.index_status();
    assert!(status.loaded_saved_index);
    println!(
        "load the saved index: {load:.2?}; {} files searchable at once",
        status.files
    );
    let started = Instant::now();
    core.reconcile();
    println!(
        "reconcile after loading (waits for the background catch-up first): {:.2?}",
        started.elapsed()
    );

    // Read by scripts/measure-macos.sh for docs/PERFORMANCE.md.
    println!("measure: crawl.files={FILES}");
    println!("measure: crawl.first_index_s={:.3}", first.as_secs_f64());
    println!("measure: crawl.warm_index_s={:.3}", warm.as_secs_f64());
    println!("measure: crawl.load_s={:.3}", load.as_secs_f64());
    println!(
        "measure: crawl.bytes_per_file={:.1}",
        bytes_of_index as f64 / FILES as f64
    );

    for (what, took) in [
        ("first index", first),
        ("warm index", warm),
        ("reconcile", unchanged),
        ("save", save),
        ("load", load),
    ] {
        assert!(took < SANITY, "{what} took {took:.2?}");
    }
}
