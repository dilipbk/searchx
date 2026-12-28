//! Prototype: every distinct name is described and searched once, whatever the
//! number of files that have it.
use super::*;
use std::collections::HashMap;
use std::time::Instant;

struct Once { names: Names, first: Vec<u32>, entries: Vec<u32> }

fn once(files: &Files, by_recency: bool) -> Once {
    let n = &files.names;
    let mut groups: HashMap<(&str, u8), Vec<u32>> = HashMap::new();
    let mut order: Vec<(&str, u8)> = Vec::new();
    for e in 0..n.len() {
        if n.flags[e] & (DEAD | ROOT) != 0 { continue; }
        let k = (n.name(e), n.flags[e] & names::FOLDER);
        groups.entry(k).or_insert_with(|| { order.push(k); Vec::new() }).push(e as u32);
    }
    for g in groups.values_mut() { g.sort_by_key(|&e| (n.keys[e as usize], e)); }
    if by_recency { order.sort_by_key(|k| n.keys[groups[k][0] as usize]); }
    let mut o = Once { names: Names::default(), first: vec![0], entries: Vec::new() };
    for k in &order {
        let g = &groups[k];
        o.names.push(k.0, n.keys[g[0] as usize], k.1);
        o.entries.extend(g);
        o.first.push(o.entries.len() as u32);
    }
    o.names.shrink_to_fit();
    o
}

impl Index {
    fn scan_once(&self, o: &Once, query: &FoldedQuery, limit: usize, filter: Filter) -> Top {
        if filter == Filter::NONE { return Top::new(limit); }
        let names = &o.names;
        let better = AtomicBool::new(false);
        (0..names.len().div_ceil(ITEMS_PER_CHUNK)).into_par_iter().with_min_len(MIN_CHUNKS_PER_TASK)
            .fold(|| (Top::new(limit), vec![0u32; ITEMS_PER_CHUNK]), |(mut top, mut survivors), chunk| {
                if better.load(AtomicOrdering::Relaxed) { top.refuse_loose(); }
                let start = chunk * ITEMS_PER_CHUNK;
                let end = (start + ITEMS_PER_CHUNK).min(names.len());
                let masks = &names.masks[start..end];
                let mut count = 0;
                if top.worst_kept_tier() < Tier::WordPrefix {
                    for (offset, (&mask, &prefix)) in masks.iter().zip(&names.prefixes[start..end]).enumerate() {
                        survivors[count] = offset as u32;
                        count += usize::from((mask & query.mask == query.mask) & (prefix & query.prefix_mask == query.prefix));
                    }
                } else {
                    for (offset, &mask) in masks.iter().enumerate() {
                        survivors[count] = offset as u32;
                        count += usize::from(mask & query.mask == query.mask);
                    }
                }
                for &offset in &survivors[..count] {
                    let i = start + offset as usize;
                    let flags = names.flags[i];
                    if !filter.admits(flags) || (flags & HIDDEN != 0 && !query.starts_with_dot) { continue; }
                    let (length, key) = (names.lengths[i], names.keys[i]);
                    let tier = match name_tier(names, i, query) {
                        Some(tier) => tier,
                        None if top.worst_kept_tier() < Tier::WordPrefix => continue,
                        None => match top.worst_tier_worth_checking(key, length).and_then(|worst| word_tier(names, i, query, worst)) {
                            Some(tier) => tier, None => continue,
                        },
                    };
                    for &e in &o.entries[o.first[i] as usize..o.first[i + 1] as usize] {
                        let key = self.files.names.keys[e as usize];
                        // Most recent first: once one is refused, so is every older one.
                        if !top.offer(Candidate { tier, key, length, index: e }, self) { break; }
                    }
                }
                if top.keeps_better_than_loose() { better.store(true, AtomicOrdering::Relaxed); }
                (top, survivors)
            })
            .map(|(top, _)| top).reduce(|| Top::new(limit), |a, b| a.merge(b, self))
    }
}


/// Every distinct shape (a name with each digit written 0) is described and
/// searched once. A Query with no digit cannot tell the names of one shape
/// apart, so the shape decides for all of them; one with digits rules shapes
/// out the same way, then reads only the digits of the shapes that are left.
struct Shapes { names: Names, first: Vec<u32>, entries: Vec<u32>, digits: Vec<u8>, digits_at: Vec<u32>, count: Vec<u16>, template: Vec<bool> }

fn shape_of(name: &str) -> String { name.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect() }

fn shapes(files: &Files) -> Shapes {
    let n = &files.names;
    let mut groups: HashMap<(String, u8), Vec<u32>> = HashMap::new();
    for e in 0..n.len() {
        if n.flags[e] & (DEAD | ROOT) != 0 { continue; }
        groups.entry((shape_of(n.name(e)), n.flags[e] & names::FOLDER)).or_default().push(e as u32);
    }
    // A shape only one name has, or whose digits are not all plain ones, is kept as the name itself.
    let mut order: Vec<((String, u8), Vec<u32>, bool)> = Vec::new();
    for ((shape, folder), g) in groups {
        let first = n.name(g[0] as usize);
        let plain = |e: u32| n.folded(e as usize).bytes().filter(u8::is_ascii_digit).count() == n.name(e as usize).bytes().filter(u8::is_ascii_digit).count();
        if g.iter().all(|&e| n.name(e as usize) == first) { order.push(((first.to_string(), folder), g, false)); }
        else if g.iter().all(|&e| plain(e)) { order.push(((shape, folder), g, true)); }
        else {
            let mut by: HashMap<&str, Vec<u32>> = HashMap::new();
            for e in g { by.entry(n.name(e as usize)).or_default().push(e); }
            for (name, g) in by { order.push(((name.to_string(), folder), g, false)); }
        }
    }
    for (_, g, _) in &mut order { g.sort_by(|&a, &b| (n.keys[a as usize], n.folded(a as usize), a).cmp(&(n.keys[b as usize], n.folded(b as usize), b))); }
    order.sort_by_key(|(_, g, _)| (n.keys[g[0] as usize], g[0]));
    let mut o = Shapes { names: Names::default(), first: vec![0], entries: vec![], digits: vec![], digits_at: vec![], count: vec![], template: vec![] };
    for ((shape, folder), g, template) in &order {
        let i = o.names.push(shape, n.keys[g[0] as usize], *folder) as usize;
        o.template.push(*template);
        // Which characters any of its names holds, digits as they are.
        o.names.masks[i] = g.iter().fold(0, |mask, &e| mask | n.masks[e as usize]);
        let count = if *template { shape.bytes().filter(|&b| b == b'0').count() } else { 0 };
        o.count.push(count as u16);
        // Two digits to a byte, the names of one shape one after another.
        o.digits_at.push(o.digits.len() as u32);
        if *template { for &e in g {
            let d: Vec<u8> = n.name(e as usize).bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
            o.digits.extend(d.chunks(2).map(|p| p[0] << 4 | p.get(1).unwrap_or(&0)));
        } }
        o.entries.extend(g);
        o.first.push(o.entries.len() as u32);
    }
    // Room to read sixteen bytes at any name's digits.
    o.digits.extend([0; 16]);
    o.names.shrink_to_fit();
    o
}

/// Marks, in the top bit of each four, which of the packed digits are `d`.
#[inline]
fn digits_equal(packed: u128, d: u8) -> u128 {
    const ONES: u128 = u128::MAX / 15;
    let x = packed ^ (ONES * d as u128);
    !(((x & (ONES * 7)) + ONES * 7) | x) & (ONES * 8)
}

/// One Query word against one shape: its digits, and where in the shape's
/// digits its first may fall, for the word anywhere and at the start of a word.
/// Every place is tested at once.
struct Run { digits: Vec<u8>, inside: u128, word: u128, always_inside: bool, always_word: bool }
struct Tests { name: Option<(Tier, u128, u128)>, initials: Option<(u128, u128)>, runs: Vec<Run> }

impl Tests {
    fn new(q: &FoldedQuery, shape: &[u8], starts: &[u16], places: &[usize]) -> Tests {
        let fits = |word: &[u8], from: usize| shape[from..].len() >= word.len() && word.iter().zip(&shape[from..]).all(|(&w, &c)| if w.is_ascii_digit() { c == b'0' } else { c == w });
        let wanted = |pairs: &mut dyn Iterator<Item = (usize, u8)>| {
            let mut test = (0u128, 0u128);
            for (at, b) in pairs {
                if b.is_ascii_digit() {
                    let shift = 124 - 4 * places.binary_search(&at).ok()?;
                    test.0 |= 15 << shift; test.1 |= u128::from(b - b'0') << shift;
                } else if shape[at] != b { return None; }
            }
            Some(test)
        };
        let text = q.text.as_bytes();
        Tests {
            name: fits(text, 0).then(|| wanted(&mut text.iter().copied().enumerate())).flatten()
                .map(|(m, v)| (if text.len() == shape.len() { Tier::ExactName } else { Tier::NamePrefix }, m, v)),
            initials: (text.len() <= starts.len()).then(|| wanted(&mut starts.iter().map(|&s| s as usize).zip(text.iter().copied()))).flatten(),
            runs: q.text.split(' ').map(|word| {
                let word = word.as_bytes();
                let lead = word.iter().position(u8::is_ascii_digit);
                let mark = |from: usize| 8u128 << (124 - 4 * places.binary_search(&(from + lead.unwrap())).unwrap());
                let (mut inside, mut at_word, mut some, mut some_word) = (0, 0, false, false);
                for from in (0..shape.len()).filter(|&from| fits(word, from)) {
                    let starts_word = starts.binary_search(&(from as u16)).is_ok();
                    some = true; some_word |= starts_word;
                    if lead.is_some() { inside |= mark(from); if starts_word { at_word |= mark(from); } }
                }
                Run { digits: word.iter().filter(|b| b.is_ascii_digit()).map(|b| b - b'0').collect(), inside, word: at_word, always_inside: lead.is_none() && some, always_word: lead.is_none() && some_word }
            }).collect(),
        }
    }
    /// The Tier short of Loose, and whether the digits rule a Loose match out.
    #[inline]
    fn tier(&self, packed: u128) -> Option<Tier> {
        let initials = || self.initials.as_ref().is_some_and(|t| packed & t.0 == t.1).then_some(Tier::Initials);
        let (mut inside, mut word) = (true, true);
        for run in &self.runs {
            if run.digits.is_empty() { inside &= run.always_inside; word &= run.always_word; }
            else {
                let mut found = run.inside;
                for (k, &d) in run.digits.iter().enumerate() { found &= digits_equal(packed, d) << (4 * k); }
                inside &= found != 0; word &= found & run.word != 0;
            }
            if !inside { return initials(); }
        }
        if let Some((tier, m, v)) = self.name { if packed & m == v { return Some(tier); } }
        if word { return Some(Tier::WordPrefix); }
        initials().or(Some(Tier::Substring))
    }
    /// Whether the digits of every Query word come in order among the name's.
    #[inline]
    fn may_be_loose(&self, packed: u128, count: usize) -> bool {
        let used = if count == 32 { u128::MAX } else { !(u128::MAX >> (4 * count)) };
        self.runs.iter().all(|run| {
            let mut left = used;
            run.digits.iter().all(|&d| {
                let found = digits_equal(packed, d) & left;
                left &= if found == 0 { 0 } else { (1u128 << (127 - found.leading_zeros())) >> 3 }.wrapping_sub(1);
                found != 0
            })
        })
    }
}

/// The Tier of a name written out in full against a Query, no better than `best`.
fn tier_of_text(name: &str, words: &[u16], q: &FoldedQuery, best: Tier, worst: Tier) -> Option<Tier> {
    if best <= Tier::NamePrefix && name.starts_with(&q.text) { return Some(if name.len() == q.text.len() { Tier::ExactName } else { Tier::NamePrefix }); }
    if best <= Tier::WordPrefix && q.starts_words_of(name, words) { return Some(Tier::WordPrefix); }
    if best <= Tier::Initials && worst >= Tier::Initials && q.starts_initials_of(name, words) { return Some(Tier::Initials); }
    if best <= Tier::Substring && worst >= Tier::Substring && q.is_inside(name) { return Some(Tier::Substring); }
    (worst >= Tier::Loose && q.abbreviates(name, words)).then_some(Tier::Loose)
}

impl Index {
    fn scan_shapes(&self, o: &Shapes, text: &str, limit: usize, filter: Filter) -> Top {
        // Loose matches show only when nothing better is found anywhere, and are slow to tell
        // from digits, so they are looked for only once nothing better is known to exist.
        if text.bytes().any(|b| b.is_ascii_digit()) {
            let top = self.scan_shapes_once(o, text, limit, filter, true);
            if top.keeps_better_than_loose() { return top; }
        }
        self.scan_shapes_once(o, text, limit, filter, false)
    }

    fn scan_shapes_once(&self, o: &Shapes, text: &str, limit: usize, filter: Filter, no_loose: bool) -> Top {
        let Some(typed) = FoldedQuery::new(text) else { return Top::new(limit) };
        if filter == Filter::NONE { return Top::new(limit); }
        let has_digits = typed.text.bytes().any(|b| b.is_ascii_digit());
        let query = FoldedQuery::new(&shape_of(&typed.text)).unwrap();
        let names = &o.names;
        let better = AtomicBool::new(no_loose);
        // One row can stand for very many names, whose digits are read: rows are shared out finely then.
        let (rows, least) = if has_digits { ((names.len() / 64).clamp(4, ITEMS_PER_CHUNK), 1) } else { (ITEMS_PER_CHUNK, MIN_CHUNKS_PER_TASK) };
        (0..names.len().div_ceil(rows)).into_par_iter().with_min_len(least)
            .fold(|| (Top::new(limit), vec![0u32; rows]), |(mut top, mut survivors), chunk| {
                if better.load(AtomicOrdering::Relaxed) { top.refuse_loose(); }
                let start = chunk * rows;
                let end = (start + rows).min(names.len());
                let mut count = 0;
                if top.worst_kept_tier() < Tier::WordPrefix {
                    for (offset, (&mask, &prefix)) in names.masks[start..end].iter().zip(&names.prefixes[start..end]).enumerate() {
                        survivors[count] = offset as u32;
                        count += usize::from((mask & typed.mask == typed.mask) & ((prefix & typed.prefix_mask == typed.prefix) | (prefix & query.prefix_mask == query.prefix)));
                    }
                } else {
                    for (offset, &mask) in names.masks[start..end].iter().enumerate() {
                        survivors[count] = offset as u32;
                        count += usize::from(mask & typed.mask == typed.mask);
                    }
                }
                for &offset in &survivors[..count] {
                    let i = start + offset as usize;
                    let flags = names.flags[i];
                    if !filter.admits(flags) || (flags & HIDDEN != 0 && !query.starts_with_dot) { continue; }
                    let (length, key) = (names.lengths[i], names.keys[i]);
                    let members = o.first[i] as usize..o.first[i + 1] as usize;
                    let query = if o.template[i] { &query } else { &typed };
                    let best = match name_tier(names, i, query) {
                        Some(tier) => tier,
                        None if top.worst_kept_tier() < Tier::WordPrefix => continue,
                        None => match top.worst_tier_worth_checking(key, length).and_then(|worst| word_tier(names, i, query, worst)) {
                            Some(tier) => tier, None => continue,
                        },
                    };
                    if !has_digits || !o.template[i] {
                        for &e in &o.entries[members] {
                            let key = self.files.names.keys[e as usize];
                            if !top.offer(Candidate { tier: best, key, length, index: e }, self) { break; }
                        }
                        continue;
                    }
                    let (folded, words, digits) = (names.folded(i), names.word_starts(i), o.count[i] as usize);
                    let places: Vec<usize> = folded.bytes().enumerate().filter(|(_, b)| *b == b'0').map(|(at, _)| at).collect();
                    let tests = (digits <= 32 && typed.text.is_ascii()).then(|| Tests::new(&typed, folded.as_bytes(), words, &places));
                    let read = |top: &mut Top, range: std::ops::Range<usize>| {
                        let mut name = folded.as_bytes().to_vec();
                        if better.load(AtomicOrdering::Relaxed) { top.refuse_loose(); }
                        for m in range {
                            let e = o.entries[m];
                            let at = o.digits_at[i] as usize + (m - o.first[i] as usize) * digits.div_ceil(2);
                            let mut tier = None;
                            if let Some(tests) = &tests {
                                let packed = u128::from_be_bytes(o.digits[at..at + 16].try_into().unwrap());
                                tier = tests.tier(packed);
                                if tier.is_none() && (top.refuses_or_better() || !tests.may_be_loose(packed, digits)) { continue; }
                            }
                            let key = self.files.names.keys[e as usize];
                            let Some(worst) = top.worst_tier_worth_checking(key, length) else { break };
                            // The names are most recent first, so no later one can be kept either.
                            if worst < best { break; }
                            if tier.is_none() {
                                if tests.is_some() && worst < Tier::Loose { continue; }
                                for (d, &place) in places.iter().enumerate() { name[place] = b'0' + if d % 2 == 0 { o.digits[at + d / 2] >> 4 } else { o.digits[at + d / 2] & 15 }; }
                                tier = tier_of_text(std::str::from_utf8(&name).unwrap(), words, &typed, best, Tier::Loose);
                            }
                            if let Some(tier) = tier { top.offer(Candidate { tier, key, length, index: e }, self); }
                        }
                        if top.keeps_better_than_loose() { better.store(true, AtomicOrdering::Relaxed); }
                    };
                    const PART: usize = 8192;
                    // The most recent ones first, alone: often they are all that can be kept.
                    let from = members.start; let len = members.len();
                    read(&mut top, from..from + len.min(PART));
                    if len > PART {
                        let parts = (1..len.div_ceil(PART)).into_par_iter().map(|p| {
                            let mut t = Top::new(limit);
                            let newest = self.files.names.keys[o.entries[from + p * PART] as usize];
                            if top.worst_tier_worth_checking(newest, length).is_none_or(|worst| worst < best) { return t; }
                            read(&mut t, from + p * PART..from + ((p + 1) * PART).min(len)); t
                        }).reduce(|| Top::new(limit), |a, b| a.merge(b, self));
                        top = top.merge(parts, self);
                    }
                }
                if top.keeps_better_than_loose() { better.store(true, AtomicOrdering::Relaxed); }
                (top, survivors)
            })
            .map(|(top, _)| top).reduce(|| Top::new(limit), |a, b| a.merge(b, self))
    }
}

/// A made-up personal drive: mostly camera, phone and screenshot names, each folder one trip or month.
fn made_up(files: &mut Files, root: u32, count: usize) {
    let mut r = Rng(7);
    let mut left = count;
    while left > 0 {
        let (y, m) = (2012 + r.below(15), 1 + r.below(12));
        let f = files.add(root, &format!("{} {y}-{m:02}", ["Trip", "Wedding", "Birthday", "Work", "Phone"][r.below(5)]), files::EntryKind::Folder, 1_300_000_000 + r.below(480_000_000) as i64);
        left -= 1;
        let style = r.below(6);
        for i in 0..(50 + r.below(900)).min(left) {
            let (d, h, mi, s) = (1 + r.below(28), r.below(24), r.below(60), r.below(60));
            let name = match style {
                0 => format!("IMG_{y}{m:02}{d:02}_{h:02}{mi:02}{s:02}.jpg"),
                1 => format!("DSC_{:04}.JPG", i + 1),
                2 => format!("IMG-{y}{m:02}{d:02}-WA{:04}.jpg", r.below(300)),
                3 => format!("Screenshot {y}-{m:02}-{d:02} {h:02}{mi:02}{s:02}.png"),
                4 => format!("VID_{y}{m:02}{d:02}_{h:02}{mi:02}{s:02}.mp4"),
                _ => format!("{} {} {}.{}", ["invoice", "report", "notes", "letter", "budget"][r.below(5)], ["final", "draft", "march", "copy", "client"][r.below(5)], r.below(4000), ["pdf", "docx", "xlsx"][r.below(3)]),
            };
            files.add(f, &name, files::EntryKind::File, 1_300_000_000 + r.below(480_000_000) as i64);
            left -= 1;
        }
    }
}

fn walk(files: &mut Files, folder: u32, path: &Path, skip: bool, budget: &mut usize) {
    let Ok(entries) = std::fs::read_dir(path) else { return };
    let entries: Vec<_> = entries.flatten().collect();
    if skip && entries.iter().any(|e| e.file_name() == "CACHEDIR.TAG") { return; }
    for e in entries {
        if *budget == 0 { return; }
        let (Ok(name), Ok(meta)) = (e.file_name().into_string(), e.metadata()) else { continue };
        let modified = meta.modified().map_or(0, files::seconds);
        let is_folder = meta.is_dir() && !disk::is_package(&name);
        let kind = if is_folder { files::EntryKind::Folder } else { files::EntryKind::File };
        let id = files.add(folder, &name, kind, modified);
        *budget -= 1;
        let p = e.path();
        let system = ["/proc", "/sys", "/dev"].iter().any(|s| p == Path::new(s));
        let read = !skip || (!name.starts_with('.') && !disk::DEPENDENCY_AND_BUILD_FOLDERS.contains(&name.as_str()));
        if is_folder && read && !system { walk(files, id, &p, skip, budget); }
    }
}

struct Rng(u64);
impl Rng { fn below(&mut self, n: usize) -> usize {
    self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15); let mut z = self.0;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) % n.max(1) as u64) as usize } }

/// Queries as people type them, made from the names themselves.
fn queries(n: &Names, count: usize) -> Vec<(&'static str, String)> {
    let mut r = Rng(42); let mut out = Vec::new();
    while out.len() < count {
        let e = r.below(n.len()); if n.flags[e] & (ROOT | DEAD) != 0 { continue; }
        let c: Vec<char> = n.folded(e).chars().collect(); if c.len() < 4 { continue; }
        let part = |a: usize, l: usize| c[a.min(c.len())..(a + l).min(c.len())].iter().collect::<String>();
        let word = |r: &mut Rng| n.word_starts(e).get(r.below(n.word_starts(e).len())).map_or(0, |&s| s as usize);
        let l = 1 + r.below(8); let (w, w2) = (word(&mut r).min(c.len() - 1), word(&mut r).min(c.len() - 1));
        out.push(match out.len() % 6 {
            0 => ("start of a name", part(0, l)),
            1 => ("start of a word", part(w, l)),
            2 => ("middle of a name", part(r.below(c.len()), 2 + r.below(5))),
            3 => ("two words", format!("{} {}", part(w, 3), part(w2, 4))),
            4 => ("letters left out", c.iter().step_by(2).take(5).collect()),
            _ => ("typo", { let mut t: Vec<char> = c[..c.len().min(8)].to_vec(); let i = r.below(t.len() - 1); t.swap(i, i + 1); t.iter().collect() }),
        });
    }
    out
}

fn bytes<T>(v: &[T]) -> usize { std::mem::size_of_val(v) }

#[test]
#[ignore]
fn compare() {
    let root = std::env::var("PROTO_ROOT").unwrap_or("/".into());
    let skip = std::env::var("PROTO_SKIP").is_ok();
    let mut index = Index::default();
    let id = index.files.root(&root);
    let t = Instant::now();
    if let Ok(n) = std::env::var("PROTO_MADE_UP") { made_up(&mut index.files, id, n.parse().unwrap()) } else { walk(&mut index.files, id, Path::new(&root), skip, &mut 6_000_000) }
    index.files.shrink_to_fit();
    let total = index.files.len() - 1;
    println!("ROOT {root} skip={skip}: {total} files and folders read in {:.1?}", t.elapsed());
    let t = Instant::now();
    let plain = once(&index.files, false);
    let distinct = plain.names.len();
    println!("distinct names {distinct} ({:.1}%), grouped in {:.1?}", 100.0 * distinct as f64 / total as f64, t.elapsed());
    let bare: std::collections::HashSet<String> = (0..distinct).map(|i| {
        let mut s = String::new();
        for c in plain.names.folded(i).chars() { if c.is_ascii_digit() { if !s.ends_with('#') { s.push('#') } } else { s.push(c) } } s }).collect();
    println!("names counted without their numbers {} ({:.1}%)", bare.len(), 100.0 * bare.len() as f64 / total as f64);

    // The names' columns; what files need whatever their names; both leave out the list of each folder's contents, which stays the same.
    let columns = |n: &Names| n.memory();
    let now = columns(&index.files.names) + 4 * total;
    let many = (0..distinct).filter(|&i| plain.first[i + 1] - plain.first[i] > 1).count();
    let in_many: usize = (0..distinct).map(|i| (plain.first[i + 1] - plain.first[i]) as usize).filter(|&c| c > 1).sum();
    // Per file: its name's number, its folder, its time. Per name: its columns, its files (one inline, more in a list), a hash table slot to find it by.
    let new = columns(&plain.names) + 12 * total + (8 + 10) * distinct + 24 * many + 4 * in_many;
    println!("MEMORY now {:.1} MB ({:.1} B/file), once {:.1} MB ({:.1} B/file), {:.2}x smaller", now as f64/1e6, now as f64/total as f64, new as f64/1e6, new as f64/total as f64, now as f64/new as f64);

    let t = Instant::now();
    let sh = shapes(&index.files);
    let ns = sh.names.len();
    let singles = (0..ns).filter(|&i| sh.first[i + 1] - sh.first[i] == 1).count();
    // Per file: its shape's number, its place in the shape's list, its folder, its time, its digits. Per shape: its columns, its lists, a hash table slot.
    let shaped = columns(&sh.names) + 20 * total - 4 * singles + sh.digits.len() + (4 + 2 + 1 + 8 + 10) * ns + 48 * (ns - singles);
    println!("ROWS {ns} ({:.1}%) templates {} in {:.1?}; MEMORY {:.1} MB ({:.1} B/file), {:.2}x smaller than now", 100.0 * ns as f64 / total as f64, sh.template.iter().filter(|o| **o).count(), t.elapsed(), shaped as f64/1e6, shaped as f64/total as f64, now as f64/shaped as f64);
    let qs = queries(&index.files.names, 600);
    let filters = [Filter::ALL, filters(Some(Scope::Folders)).1, filters(Some(Scope::FileType(FileType::Image))).1];
    let list = |t: Top| t.into_sorted().iter().map(|c| (c.tier, c.key, c.length, c.index)).collect::<Vec<_>>();
    let (mut checked, mut wrong) = (0, 0);
    for (_, text) in &qs { let Some(q) = FoldedQuery::new(text) else { continue }; for f in filters { for limit in [1, 50] {
        let a = list(index.scan(&index.files.names, &q, limit, f));
        for o in [&plain] { checked += 1; wrong += usize::from(a != list(index.scan_once(o, &q, limit, f))); }
        checked += 1; let b = list(index.scan_shapes(&sh, text, limit, f)); if a != b { wrong += 1; if wrong < 6 { println!("DIFFERS {text:?} limit {limit}: {:?} / {:?}", a.iter().zip(&b).find(|(a, b)| a != b), (a.len(), b.len())); } }
    } } }
    println!("RESULTS compared {checked}, different {wrong}");
    assert_eq!(wrong, 0);

    let mut times: Vec<[Vec<f64>; 3]> = qs.iter().map(|_| Default::default()).collect();
    for _ in 0..7 { for (i, (_, text)) in qs.iter().enumerate() {
        let Some(q) = FoldedQuery::new(text) else { continue };
        let mut time = |k: usize, f: &dyn Fn() -> Top| { let t = Instant::now(); std::hint::black_box(f()); times[i][k].push(t.elapsed().as_secs_f64() * 1e3); };
        time(0, &|| index.scan(&index.files.names, &q, 50, Filter::ALL));
        time(1, &|| index.scan_once(&plain, &q, 50, Filter::ALL));
        time(2, &|| index.scan_shapes(&sh, text, 50, Filter::ALL));
    } }
    let med = |v: &Vec<f64>| { let mut v = v.clone(); v.sort_by(f64::total_cmp); v.get(v.len() / 2).copied().unwrap_or(0.0) };
    println!("{:<18} {:>9} {:>14} {:>14}   (median ms, then slowest query)", "query", "now", "once", "shapes");
    for label in ["start of a name", "start of a word", "middle of a name", "two words", "letters left out", "typo", "with a digit", "no digit", "ALL"] {
        let mut cell = [(0.0, 0.0); 3];
        for (k, cell) in cell.iter_mut().enumerate() {
            let mut m: Vec<f64> = qs.iter().zip(&times).filter(|((l, q), _)| *l == label || label == "ALL" || (label == "with a digit" && q.bytes().any(|b| b.is_ascii_digit())) || (label == "no digit" && !q.bytes().any(|b| b.is_ascii_digit()))).map(|(_, t)| med(&t[k])).collect();
            m.sort_by(f64::total_cmp); if m.is_empty() { m.push(0.0) } *cell = (m[m.len() / 2], m[m.len() - 1]);
        }
        println!("{label:<18} {}", cell.iter().map(|(a, b)| format!("{a:6.3}/{b:6.3}")).collect::<Vec<_>>().join("  "));
    }
    for k in [0, 2] {
        let mut slow: Vec<(f64, &str)> = qs.iter().zip(&times).map(|((_, q), t)| (med(&t[k]), q.as_str())).collect();
        slow.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("SLOWEST {}: {}", ["now", "", "shapes"][k], slow[..6].iter().map(|(t, q)| format!("{q:?} {t:.1}")).collect::<Vec<_>>().join(", "));
    }
    let _ = bytes(&[0u8]);
}
