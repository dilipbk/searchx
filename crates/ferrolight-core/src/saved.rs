//! The saved file index: one file in the data directory, so the next start
//! does not read the whole folder again before it can answer.
//!
//! # Format, version 1
//!
//! All numbers are little-endian.
//!
//! ```text
//! header   8 bytes   "FLINDEX\0"
//!          u32       version, 1
//!          u32       reserved, 0
//!          u64       payload length in bytes
//!          u64       FNV-1a 64-bit hash of the payload
//! payload  u32       length of the indexed folder's path, then its UTF-8 bytes
//!          u64       folders that could not be read, as last counted
//!          u64       names that were not Unicode, as last counted
//!          u64       number of entries
//!          entries   each: u32 parent (the number of an earlier entry, or
//!                    u32::MAX for the indexed folder), u8 kind (0 file, 1
//!                    folder), i64 modified (seconds since 1970), u16 name
//!                    length, then the name's UTF-8 bytes
//! ```
//!
//! Entries are written folder by folder from the top, so every entry's parent
//! comes before it. The file is written beside its final name and then renamed
//! over it, so a crash never leaves half a file under that name. Anything that
//! does not read back exactly (a missing, short, damaged or other-version file,
//! or one for another folder) is ignored and the folder is read from scratch.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::files::{EntryKind, Files};

/// The saved index's file name in the data directory.
pub(crate) const FILE_NAME: &str = "file-index.bin";
const TEMPORARY_NAME: &str = "file-index.bin.tmp";

const MAGIC: &[u8; 8] = b"FLINDEX\0";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 4 + 8 + 8;
const NO_PARENT: u32 = u32::MAX;

/// What is counted beside the entries.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Counts {
    pub unreadable_folders: u64,
    pub non_unicode_names: u64,
}

/// The saved form of the tree under `root` in `files`.
pub(crate) fn encode(files: &Files, root: u32, counts: Counts) -> Vec<u8> {
    let root_path = files.name(root).as_bytes();
    let mut payload = Vec::with_capacity(64 + files.len() * 40);
    payload.extend_from_slice(&(root_path.len() as u32).to_le_bytes());
    payload.extend_from_slice(root_path);
    payload.extend_from_slice(&counts.unreadable_folders.to_le_bytes());
    payload.extend_from_slice(&counts.non_unicode_names.to_le_bytes());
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
    let mut file = Vec::with_capacity(HEADER + payload.len());
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&VERSION.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    file.extend_from_slice(&fnv1a(&payload).to_le_bytes());
    file.extend_from_slice(&payload);
    file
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

/// The file index saved in `data_dir` for the folder at `root`, if there is one
/// that reads back whole.
pub(crate) fn load(data_dir: &Path, root: &str) -> Option<(Files, Counts)> {
    let bytes = fs::read(data_dir.join(FILE_NAME)).ok()?;
    decode(&bytes, root)
}

fn decode(bytes: &[u8], root: &str) -> Option<(Files, Counts)> {
    let mut header = Reader { bytes, at: 0 };
    if header.take(8)? != MAGIC || header.u32()? != VERSION || header.u32()? != 0 {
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
    let root_length = reader.u32()? as usize;
    if reader.take(root_length)? != root.as_bytes() {
        return None;
    }
    let counts = Counts {
        unreadable_folders: reader.u64()?,
        non_unicode_names: reader.u64()?,
    };
    let count = reader.u64()?;
    let mut files = Files::default();
    let root = files.root(root);
    // Each saved entry's number in the rebuilt index, if it is a folder.
    let mut folders: Vec<Option<u32>> = Vec::new();
    for _ in 0..count {
        let parent = match reader.u32()? {
            NO_PARENT => root,
            number => (*folders.get(number as usize)?)?,
        };
        let kind = match reader.u8()? {
            0 => EntryKind::File,
            1 => EntryKind::Folder,
            _ => return None,
        };
        let modified = reader.i64()?;
        let name_length = reader.u16()? as usize;
        let name = std::str::from_utf8(reader.take(name_length)?).ok()?;
        let entry = files.add(parent, name, kind, modified);
        folders.push((kind == EntryKind::Folder).then_some(entry));
    }
    if reader.at != payload.len() {
        return None;
    }
    files.shrink_to_fit();
    Some((files, counts))
}

/// Reads numbers and bytes from the front of a buffer; `None` past its end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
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
