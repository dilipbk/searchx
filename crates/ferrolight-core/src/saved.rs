//! The saved file index: one file in the data directory, so the next start
//! does not read the whole folder again before it can answer.
//!
//! # Format, version 2
//!
//! All numbers are little-endian.
//!
//! ```text
//! header   8 bytes   "FLINDEX\0"
//!          u32       version, 2
//!          u32       reserved, 0
//!          u64       payload length in bytes
//!          u64       FNV-1a 64-bit hash of the payload
//! payload  u64       folders that could not be read, as last counted
//!          u64       names that were not Unicode, as last counted
//!          u32       number of indexed folders
//!          folders   each: u32 length of the indexed folder's path, then its
//!                    UTF-8 bytes; u64 number of entries; then the entries,
//!                    each: u32 parent (the number of an earlier entry of
//!                    this folder, or u32::MAX for the indexed folder), u8
//!                    kind (0 file, 1 folder), i64 modified (seconds since
//!                    1970), u16 name length, then the name's UTF-8 bytes
//! ```
//!
//! Version 1, written before several folders could be indexed, is read too:
//! its payload is one folder's path, the two counts, then that folder's
//! entries as above.
//!
//! Entries are written folder by folder from the top, so every entry's parent
//! comes before it. The file is written beside its final name and then renamed
//! over it, so a crash never leaves half a file under that name. Anything that
//! does not read back exactly (a missing, short, damaged or other-version file)
//! is ignored and every folder is read from scratch. A folder saved that is not
//! indexed now is left out; one indexed now that was not saved is read from
//! scratch. Whether an indexed folder is an Item itself is not saved, as it
//! follows from the folders indexed now.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::files::{EntryKind, Files};

/// The saved index's file name in the data directory.
pub(crate) const FILE_NAME: &str = "file-index.bin";
const TEMPORARY_NAME: &str = "file-index.bin.tmp";

const MAGIC: &[u8; 8] = b"FLINDEX\0";
const VERSION: u32 = 2;
/// The version written when only one folder could be indexed; still read.
const VERSION_ONE: u32 = 1;
const HEADER: usize = 8 + 4 + 4 + 8 + 8;
const NO_PARENT: u32 = u32::MAX;

/// What is counted beside the entries.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts {
    pub unreadable_folders: u64,
    pub non_unicode_names: u64,
}

/// The saved form of the trees under `roots` in `files`.
pub(crate) fn encode(files: &Files, roots: &[u32], counts: Counts) -> Vec<u8> {
    let mut payload = Vec::with_capacity(64 + files.len() * 40);
    payload.extend_from_slice(&counts.unreadable_folders.to_le_bytes());
    payload.extend_from_slice(&counts.non_unicode_names.to_le_bytes());
    payload.extend_from_slice(&(roots.len() as u32).to_le_bytes());
    for &root in roots {
        encode_tree(files, root, &mut payload);
    }
    let mut file = Vec::with_capacity(HEADER + payload.len());
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&VERSION.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    file.extend_from_slice(&fnv1a(&payload).to_le_bytes());
    file.extend_from_slice(&payload);
    file
}

/// Appends the root's path and every entry under it to `payload`.
fn encode_tree(files: &Files, root: u32, payload: &mut Vec<u8>) {
    let root_path = files.root_path(root).as_bytes();
    payload.extend_from_slice(&(root_path.len() as u32).to_le_bytes());
    payload.extend_from_slice(root_path);
    let count_at = payload.len();
    payload.extend_from_slice(&0u64.to_le_bytes());
    // Breadth first: each folder's number is known before its contents are written.
    let mut written: u64 = 0;
    let mut queue = std::collections::VecDeque::from([(root, NO_PARENT)]);
    while let Some((folder, number)) = queue.pop_front() {
        for &entry in files.children(folder) {
            let name = files.name(entry).as_bytes();
            let Ok(name_length) = u16::try_from(name.len()) else {
                continue;
            };
            let kind = files.kind(entry);
            payload.extend_from_slice(&number.to_le_bytes());
            payload.push(match kind {
                EntryKind::File => 0,
                EntryKind::Folder => 1,
            });
            payload.extend_from_slice(&files.modified(entry).to_le_bytes());
            payload.extend_from_slice(&name_length.to_le_bytes());
            payload.extend_from_slice(name);
            if kind == EntryKind::Folder {
                queue.push_back((entry, written as u32));
            }
            written += 1;
        }
    }
    payload[count_at..count_at + 8].copy_from_slice(&written.to_le_bytes());
}

/// Writes `bytes` as the saved index in `data_dir`, replacing any before it at once.
pub(crate) fn write(data_dir: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let temporary = data_dir.join(TEMPORARY_NAME);
    {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&temporary, data_dir.join(FILE_NAME))
}

/// The file index saved in `data_dir`, holding each of `roots` that was
/// saved, if there is a saved index that reads back whole. A root not saved
/// is not in it; a saved root not among `roots` is left out.
pub(crate) fn load(data_dir: &Path, roots: &[&str]) -> Option<(Files, Counts)> {
    let bytes = fs::read(data_dir.join(FILE_NAME)).ok()?;
    decode(&bytes, roots)
}

fn decode(bytes: &[u8], roots: &[&str]) -> Option<(Files, Counts)> {
    let mut header = Reader { bytes, at: 0 };
    if header.take(8)? != MAGIC {
        return None;
    }
    let version = header.u32()?;
    if header.u32()? != 0 {
        return None;
    }
    let length = usize::try_from(header.u64()?).ok()?;
    let hash = header.u64()?;
    let payload = header.take(length)?;
    if header.at != bytes.len() || fnv1a(payload) != hash {
        return None;
    }
    let mut reader = Reader {
        bytes: payload,
        at: 0,
    };
    let mut files = Files::default();
    let counts = match version {
        VERSION => {
            let counts = read_counts(&mut reader)?;
            let saved_roots = reader.u32()?;
            for _ in 0..saved_roots {
                let root = reader.text_u32()?;
                decode_tree(&mut reader, &mut files, root, roots)?;
            }
            counts
        }
        VERSION_ONE => {
            let root = reader.text_u32()?;
            let counts = read_counts(&mut reader)?;
            decode_tree(&mut reader, &mut files, root, roots)?;
            counts
        }
        _ => return None,
    };
    if reader.at != payload.len() {
        return None;
    }
    files.shrink_to_fit();
    Some((files, counts))
}

fn read_counts(reader: &mut Reader) -> Option<Counts> {
    Some(Counts {
        unreadable_folders: reader.u64()?,
        non_unicode_names: reader.u64()?,
    })
}

/// Reads the entries saved under the root at `path` into `files`, if `path`
/// is one of `wanted`; otherwise reads past them.
fn decode_tree(reader: &mut Reader, files: &mut Files, path: &str, wanted: &[&str]) -> Option<()> {
    let count = reader.u64()?;
    let keep = wanted.contains(&path) && files.find_root(path).is_none();
    let root = keep.then(|| files.root(path));
    // Each saved entry's number in the rebuilt index, if it is a folder.
    let mut folders: Vec<Option<u32>> = Vec::new();
    for _ in 0..count {
        let parent = reader.u32()?;
        let kind = match reader.u8()? {
            0 => EntryKind::File,
            1 => EntryKind::Folder,
            _ => return None,
        };
        let modified = reader.i64()?;
        let name_length = reader.u16()? as usize;
        let name = std::str::from_utf8(reader.take(name_length)?).ok()?;
        let Some(root) = root else {
            // Still checked, so a damaged entry is noticed wherever it is.
            if parent != NO_PARENT && parent as usize >= folders.len() {
                return None;
            }
            folders.push(None);
            continue;
        };
        let parent = match parent {
            NO_PARENT => root,
            number => (*folders.get(number as usize)?)?,
        };
        let entry = files.add(parent, name, kind, modified);
        folders.push((kind == EntryKind::Folder).then_some(entry));
    }
    Some(())
}

/// Reads numbers and bytes from the front of a buffer; `None` past its end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// Text written as a u32 length and then its UTF-8 bytes.
    fn text_u32(&mut self) -> Option<&'a str> {
        let length = self.u32()? as usize;
        std::str::from_utf8(self.take(length)?).ok()
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.array()?))
    }

    fn i64(&mut self) -> Option<i64> {
        Some(i64::from_le_bytes(self.array()?))
    }
}

/// The 64-bit FNV-1a hash: enough to tell a damaged file from a whole one.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two folders, each holding a folder with a file in it.
    fn two_trees() -> (Files, [u32; 2]) {
        let mut files = Files::default();
        let work = files.root("/work");
        let plans = files.add(work, "Plans", EntryKind::Folder, 10);
        files.add(plans, "plan.txt", EntryKind::File, 11);
        let photos = files.root("/photos");
        let trips = files.add(photos, "Trips", EntryKind::Folder, 20);
        files.add(trips, "beach.jpg", EntryKind::File, 21);
        (files, [work, photos])
    }

    fn locators(files: &Files) -> Vec<String> {
        let mut locators: Vec<String> = (0..files.len() as u32)
            .filter(|&entry| !files.is_root(entry) && !files.is_dead(entry))
            // Locators join their parts with the platform's separator.
            .map(|entry| files.locator(entry).replace('\\', "/"))
            .collect();
        locators.sort();
        locators
    }

    const COUNTS: Counts = Counts {
        unreadable_folders: 3,
        non_unicode_names: 4,
    };

    #[test]
    fn every_saved_folder_reads_back_whole() {
        let (files, roots) = two_trees();

        let (read, counts) =
            decode(&encode(&files, &roots, COUNTS), &["/work", "/photos"]).unwrap();

        assert_eq!(counts, COUNTS);
        assert_eq!(locators(&read), locators(&files));
    }

    #[test]
    fn a_saved_folder_not_asked_for_is_left_out_and_one_not_saved_is_missing() {
        let (files, roots) = two_trees();

        let (read, _) = decode(&encode(&files, &roots, COUNTS), &["/photos", "/music"]).unwrap();

        assert_eq!(
            locators(&read),
            ["/photos/Trips", "/photos/Trips/beach.jpg"]
        );
        assert!(read.find_root("/work").is_none());
        assert!(read.find_root("/music").is_none());
    }

    #[test]
    fn an_index_saved_as_version_one_is_read() {
        let (files, roots) = two_trees();
        // Version 1: the folder's path, the counts, then its entries.
        let mut tree = Vec::new();
        encode_tree(&files, roots[0], &mut tree);
        let path_end = 4 + "/work".len();
        let mut payload = tree[..path_end].to_vec();
        payload.extend_from_slice(&COUNTS.unreadable_folders.to_le_bytes());
        payload.extend_from_slice(&COUNTS.non_unicode_names.to_le_bytes());
        payload.extend_from_slice(&tree[path_end..]);
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&VERSION_ONE.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&fnv1a(&payload).to_le_bytes());
        bytes.extend_from_slice(&payload);

        let (read, counts) = decode(&bytes, &["/work"]).unwrap();

        assert_eq!(counts, COUNTS);
        assert_eq!(locators(&read), ["/work/Plans", "/work/Plans/plan.txt"]);
    }

    #[test]
    fn a_damaged_entry_in_a_folder_not_asked_for_still_makes_the_file_unusable() {
        let (files, roots) = two_trees();
        let mut bytes = encode(&files, &roots, COUNTS);
        // The first entry's parent, in the first folder saved: one that does
        // not exist. The hash is made to match, so only the entry is wrong.
        let first_parent = HEADER + 8 + 8 + 4 + 4 + "/work".len() + 8;
        bytes[first_parent..first_parent + 4].copy_from_slice(&7u32.to_le_bytes());
        let payload = bytes[HEADER..].to_vec();
        bytes[HEADER - 8..HEADER].copy_from_slice(&fnv1a(&payload).to_le_bytes());

        assert!(decode(&bytes, &["/photos"]).is_none());
        assert!(decode(&bytes, &["/work"]).is_none());
    }
}
