//! The core's defaults for a Windows user folder, on a tree each test writes:
//! what Windows marks Hidden or System, `AppData`, the old junctions such as
//! `My Documents`, and cloud files that are not on the computer. The dot-file
//! rules are the same on every system, and are tested in `indexing.rs`.

#![cfg(windows)]

mod support;

use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

use ferrolight_core::{Core, IndexState};
use support::{eventually, eventually_found, file, folder, found, TempFolder};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM,
    INVALID_FILE_ATTRIBUTES,
};

/// A Core indexing `tree`, already in line with the disk.
fn indexing(tree: &TempFolder) -> Core {
    let core = Core::new();
    core.index_folder(tree.path(), None).unwrap();
    core.reconcile();
    core
}

/// A Core indexing `tree`, once it follows changes as they happen.
fn watching(tree: &TempFolder) -> Core {
    let core = indexing(tree);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });
    core
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// Adds `marks` (Windows file attributes) to what is at `path`, itself and not
/// what a link at `path` leads to.
fn mark(path: &Path, marks: u32) {
    let path = wide(path);
    // SAFETY: `path` is NUL-terminated.
    unsafe {
        let attributes = GetFileAttributesW(path.as_ptr());
        assert_ne!(attributes, INVALID_FILE_ATTRIBUTES);
        assert_ne!(SetFileAttributesW(path.as_ptr(), attributes | marks), 0);
    }
}

/// Writes an empty file at `relative` in `tree`, created with the Windows file
/// attributes `marks`, as Windows creates `NTUSER.DAT` or `desktop.ini`.
fn marked_file(tree: &TempFolder, relative: &str, marks: u32) {
    let path = tree.at(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .attributes(marks)
        .open(&path)
        .unwrap();
}

#[test]
fn files_windows_marks_hidden_or_system_are_left_out() {
    let tree = TempFolder::new("hiddenfiles");
    marked_file(&tree, "NTUSER.DAT", FILE_ATTRIBUTE_HIDDEN);
    marked_file(
        &tree,
        "Documents/desktop.ini",
        FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM,
    );
    marked_file(&tree, "Pictures/thumbs.db", FILE_ATTRIBUTE_SYSTEM);
    tree.file("Documents/desktop notes.txt");
    tree.file("Pictures/thumbs up.png");
    let core = indexing(&tree);

    assert_eq!(found(&core, "ntuser"), []);
    assert_eq!(
        found(&core, "desktop"),
        [file(tree.at("Documents/desktop notes.txt"))]
    );
    assert_eq!(
        found(&core, "thumbs"),
        [file(tree.at("Pictures/thumbs up.png"))]
    );
}

#[test]
fn a_folder_windows_marks_hidden_or_system_is_found_but_its_contents_are_skipped() {
    let tree = TempFolder::new("hiddenfolders");
    tree.file("Private/needle one.txt");
    tree.file("Protected/needle two.txt");
    tree.file("Open/needle three.txt");
    mark(&tree.at("Private"), FILE_ATTRIBUTE_HIDDEN);
    mark(&tree.at("Protected"), FILE_ATTRIBUTE_SYSTEM);
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("Open/needle three.txt"))]
    );
    assert_eq!(found(&core, "private"), [folder(tree.at("Private"))]);
    assert_eq!(found(&core, "protected"), [folder(tree.at("Protected"))]);
}

#[test]
fn the_contents_of_appdata_are_skipped_but_the_folder_is_found() {
    let tree = TempFolder::new("appdata");
    tree.file("AppData/Local/Google/Chrome/needle.log");
    tree.file("AppData/Roaming/needle.json");
    tree.file("Documents/needle.docx");
    // As Windows marks it.
    mark(&tree.at("AppData"), FILE_ATTRIBUTE_HIDDEN);
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("Documents/needle.docx"))]
    );
    assert_eq!(found(&core, "appdata"), [folder(tree.at("AppData"))]);
    assert_eq!(found(&core, "roaming"), []);
}

#[test]
fn the_contents_of_appdata_are_skipped_even_when_it_is_not_marked_hidden() {
    let tree = TempFolder::new("appdataunhidden");
    tree.file("AppData/Local/needle.log");
    tree.file("Documents/needle.docx");
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("Documents/needle.docx"))]
    );
    assert_eq!(found(&core, "appdata"), [folder(tree.at("AppData"))]);
}

/// Makes a junction at `link` to the folder at `target`, as Windows makes
/// `My Documents`; junctions need no special right, unlike symbolic links.
fn junction(link: &Path, target: &Path) {
    let made = Command::new("cmd")
        .arg("/C")
        .arg("mklink")
        .arg("/J")
        .arg(link)
        .arg(target)
        .output()
        .unwrap();
    assert!(made.status.success(), "mklink failed: {made:?}");
}

#[test]
fn the_old_junctions_windows_marks_hidden_and_system_are_left_out() {
    let tree = TempFolder::new("junctions");
    tree.file("Documents/needle.docx");
    junction(&tree.at("My Documents"), &tree.at("Documents"));
    mark(
        &tree.at("My Documents"),
        FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM,
    );
    let core = indexing(&tree);

    assert_eq!(found(&core, "my documents"), []);
    // Found once, where it is, not again through the junction.
    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("Documents/needle.docx"))]
    );
}

#[test]
fn a_junction_that_is_not_marked_is_a_file_item_that_is_never_followed() {
    let tree = TempFolder::new("plainjunction");
    tree.file("Real/needle.txt");
    junction(&tree.at("Shortcut to Real"), &tree.at("Real"));
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "shortcut"),
        [file(tree.at("Shortcut to Real"))]
    );
    assert_eq!(found(&core, "needle"), [file(tree.at("Real/needle.txt"))]);
}

#[test]
fn a_file_written_in_appdata_while_watching_is_never_found() {
    let tree = TempFolder::new("appdatawatch");
    tree.file("AppData/Local/old.log");
    tree.file("Documents/old.txt");
    mark(&tree.at("AppData"), FILE_ATTRIBUTE_HIDDEN);
    let core = watching(&tree);

    tree.file("AppData/Local/Temp/fresh one.log");
    tree.file("Documents/fresh two.txt");

    // Once the file in Documents is found, the one in AppData was reported
    // before it, if at all.
    eventually_found(&core, "fresh", &[file(tree.at("Documents/fresh two.txt"))]);
}

#[test]
fn a_top_folder_marked_hidden_while_watching_keeps_its_item_and_loses_its_contents() {
    let tree = TempFolder::new("hiddenlater");
    tree.file("Secrets/needle.txt");
    let core = watching(&tree);
    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("Secrets/needle.txt"))]
    );

    mark(&tree.at("Secrets"), FILE_ATTRIBUTE_HIDDEN);

    eventually_found(&core, "needle", &[]);
    assert_eq!(found(&core, "secrets"), [folder(tree.at("Secrets"))]);
}

#[test]
fn a_file_marked_hidden_while_watching_is_left_out() {
    let tree = TempFolder::new("hiddenfilelater");
    tree.file("Documents/needle.txt");
    let core = watching(&tree);

    mark(&tree.at("Documents/needle.txt"), FILE_ATTRIBUTE_HIDDEN);

    eventually_found(&core, "needle", &[]);
}

#[test]
fn a_folder_made_at_the_top_while_watching_is_followed_inside() {
    let tree = TempFolder::new("newtop");
    tree.file("Documents/old.txt");
    let core = watching(&tree);

    tree.folder("Projects");
    eventually_found(&core, "projects", &[folder(tree.at("Projects"))]);
    tree.file("Projects/Deeper/fresh idea.txt");

    eventually_found(
        &core,
        "fresh",
        &[file(tree.at("Projects/Deeper/fresh idea.txt"))],
    );
}

/// A cloud sync root made with the Cloud Files API, as OneDrive makes one,
/// counting every time Windows asks it to fetch something.
mod cloud {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    use windows_sys::Win32::Storage::CloudFilters::*;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO,
    };

    use super::wide;

    /// Times Windows asked for a file's contents.
    pub static DATA_FETCHES: AtomicUsize = AtomicUsize::new(0);
    /// Times Windows asked for a folder's listing.
    pub static LISTING_FETCHES: AtomicUsize = AtomicUsize::new(0);
    /// What each fetch was for, to say so when a test fails.
    pub static FETCHED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// What was fetched, by path, since the counts were last read.
    pub fn fetched() -> Vec<String> {
        FETCHED.lock().unwrap().clone()
    }

    fn note(kind: &str, info: *const CF_CALLBACK_INFO) {
        // SAFETY: Windows passes a valid CF_CALLBACK_INFO with a NUL-terminated path.
        let path = unsafe {
            let path = (*info).NormalizedPath;
            let len = (0..).take_while(|&i| *path.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(path, len))
        };
        FETCHED.lock().unwrap().push(format!("{kind} {path}"));
    }

    unsafe extern "system" fn fetch_data(
        info: *const CF_CALLBACK_INFO,
        _parameters: *const CF_CALLBACK_PARAMETERS,
    ) {
        DATA_FETCHES.fetch_add(1, Ordering::SeqCst);
        note("data", info);
        // Left unanswered: whoever asked fails after Windows' timeout.
    }

    unsafe extern "system" fn fetch_placeholders(
        info: *const CF_CALLBACK_INFO,
        _parameters: *const CF_CALLBACK_PARAMETERS,
    ) {
        LISTING_FETCHES.fetch_add(1, Ordering::SeqCst);
        note("listing", info);
        // Answered with nothing more to list, so a listing that asked goes on.
        // SAFETY: the operation is built from the callback's own keys.
        unsafe {
            let info = &*info;
            let operation = CF_OPERATION_INFO {
                StructSize: size_of::<CF_OPERATION_INFO>() as u32,
                Type: CF_OPERATION_TYPE_TRANSFER_PLACEHOLDERS,
                ConnectionKey: info.ConnectionKey,
                TransferKey: info.TransferKey,
                CorrelationVector: info.CorrelationVector,
                SyncStatus: std::ptr::null(),
                RequestKey: info.RequestKey,
            };
            let mut parameters = CF_OPERATION_PARAMETERS {
                ParamSize: (std::mem::offset_of!(CF_OPERATION_PARAMETERS, Anonymous)
                    + size_of::<CF_OPERATION_PARAMETERS_0_4>()) as u32,
                Anonymous: CF_OPERATION_PARAMETERS_0 {
                    TransferPlaceholders: CF_OPERATION_PARAMETERS_0_4 {
                        Flags: CF_OPERATION_TRANSFER_PLACEHOLDERS_FLAG_DISABLE_ON_DEMAND_POPULATION,
                        CompletionStatus: 0,
                        PlaceholderTotalCount: 0,
                        PlaceholderArray: std::ptr::null_mut(),
                        PlaceholderCount: 0,
                        EntriesProcessed: 0,
                    },
                },
            };
            CfExecute(&operation, &mut parameters);
        }
    }

    /// A sync root at `path`, registered and connected until dropped.
    pub struct SyncRoot {
        path: PathBuf,
        key: CF_CONNECTION_KEY,
    }

    impl SyncRoot {
        /// Registers and connects a sync root at the folder at `path`, which is
        /// itself all on the computer; `Err` with Windows' answer if refused.
        pub fn new(path: &Path) -> Result<Self, String> {
            let name = wide(Path::new("Ferrolight test"));
            let version = wide(Path::new("1"));
            let identity = b"ferrolight-test";
            let registration = CF_SYNC_REGISTRATION {
                StructSize: size_of::<CF_SYNC_REGISTRATION>() as u32,
                ProviderName: name.as_ptr(),
                ProviderVersion: version.as_ptr(),
                SyncRootIdentity: identity.as_ptr().cast(),
                SyncRootIdentityLength: identity.len() as u32,
                FileIdentity: std::ptr::null(),
                FileIdentityLength: 0,
                ProviderId: windows_sys::core::GUID::from_u128(
                    0x5f0c_6a1e_8a2b_4d7c_9e41_f3c2_7b9d_0a11,
                ),
            };
            let policies = CF_SYNC_POLICIES {
                StructSize: size_of::<CF_SYNC_POLICIES>() as u32,
                Hydration: CF_HYDRATION_POLICY {
                    Primary: CF_HYDRATION_POLICY_FULL,
                    Modifier: CF_HYDRATION_POLICY_MODIFIER_NONE,
                },
                // A folder's listing is fetched when it is first listed, unless
                // it was made with everything in it.
                Population: CF_POPULATION_POLICY {
                    Primary: CF_POPULATION_POLICY_FULL,
                    Modifier: CF_POPULATION_POLICY_MODIFIER_NONE,
                },
                InSync: CF_INSYNC_POLICY_NONE,
                HardLink: CF_HARDLINK_POLICY_NONE,
                PlaceholderManagement: CF_PLACEHOLDER_MANAGEMENT_POLICY_DEFAULT,
            };
            let root = wide(path);
            let callbacks = [
                CF_CALLBACK_REGISTRATION {
                    Type: CF_CALLBACK_TYPE_FETCH_DATA,
                    Callback: Some(fetch_data),
                },
                CF_CALLBACK_REGISTRATION {
                    Type: CF_CALLBACK_TYPE_FETCH_PLACEHOLDERS,
                    Callback: Some(fetch_placeholders),
                },
                CF_CALLBACK_REGISTRATION {
                    Type: CF_CALLBACK_TYPE_NONE,
                    Callback: None,
                },
            ];
            let mut key: CF_CONNECTION_KEY = 0;
            // SAFETY: every pointer is to a live, NUL-terminated or sized value.
            unsafe {
                let registered = CfRegisterSyncRoot(
                    root.as_ptr(),
                    &registration,
                    &policies,
                    CF_REGISTER_FLAG_DISABLE_ON_DEMAND_POPULATION_ON_ROOT,
                );
                if registered < 0 {
                    return Err(format!("CfRegisterSyncRoot: {registered:#x}"));
                }
                let connected = CfConnectSyncRoot(
                    root.as_ptr(),
                    callbacks.as_ptr(),
                    std::ptr::null(),
                    CF_CONNECT_FLAG_NONE,
                    &mut key,
                );
                if connected < 0 {
                    CfUnregisterSyncRoot(root.as_ptr());
                    return Err(format!("CfConnectSyncRoot: {connected:#x}"));
                }
            }
            Ok(Self {
                path: path.to_path_buf(),
                key,
            })
        }

        /// Makes a placeholder of a file of `size` bytes (none of them on the
        /// computer), or of a folder whose listing is fetched when it is
        /// listed, named `name` in the folder at `relative`.
        pub fn placeholder(&self, relative: &str, name: &str, is_folder: bool, size: i64) {
            let base = wide(&self.path.join(relative));
            let name = wide(Path::new(name));
            let identity = b"id";
            let mut info = CF_PLACEHOLDER_CREATE_INFO {
                RelativeFileName: name.as_ptr(),
                FsMetadata: CF_FS_METADATA {
                    BasicInfo: FILE_BASIC_INFO {
                        CreationTime: 133_000_000_000_000_000,
                        LastAccessTime: 133_000_000_000_000_000,
                        LastWriteTime: 133_000_000_000_000_000,
                        ChangeTime: 133_000_000_000_000_000,
                        FileAttributes: if is_folder {
                            FILE_ATTRIBUTE_DIRECTORY
                        } else {
                            FILE_ATTRIBUTE_NORMAL
                        },
                    },
                    FileSize: if is_folder { 0 } else { size },
                },
                FileIdentity: identity.as_ptr().cast(),
                FileIdentityLength: identity.len() as u32,
                Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC,
                Result: 0,
                CreateUsn: 0,
            };
            let mut processed = 0;
            // SAFETY: `info` and the strings it points to outlive the call.
            let made = unsafe {
                CfCreatePlaceholders(
                    base.as_ptr(),
                    &mut info,
                    1,
                    CF_CREATE_FLAG_NONE,
                    &mut processed,
                )
            };
            assert!(
                made >= 0 && info.Result >= 0,
                "CfCreatePlaceholders: {made:#x}, {:#x}",
                info.Result
            );
        }
    }

    impl Drop for SyncRoot {
        fn drop(&mut self) {
            let root = wide(&self.path);
            // SAFETY: the key and path are the ones connected and registered.
            unsafe {
                CfDisconnectSyncRoot(self.key);
                CfUnregisterSyncRoot(root.as_ptr());
            }
        }
    }
}

#[test]
fn cloud_files_are_indexed_by_name_and_nothing_is_fetched() {
    use std::sync::atomic::Ordering;

    let tree = TempFolder::new("cloud");
    let root = match cloud::SyncRoot::new(tree.path()) {
        Ok(root) => root,
        // CI sets this, so the test cannot pass there without running.
        Err(why) if std::env::var_os("FERROLIGHT_REQUIRE_CLOUD_FILES").is_none() => {
            eprintln!("skipped: this computer refused a cloud sync root ({why})");
            return;
        }
        Err(why) => panic!("a cloud sync root could not be made: {why}"),
    };
    root.placeholder("", "cloud report.pdf", false, 4_000_000);
    root.placeholder("", "Cloud Photos", true, 0);
    tree.file("local notes.txt");
    let before = (
        cloud::DATA_FETCHES.load(Ordering::SeqCst),
        cloud::LISTING_FETCHES.load(Ordering::SeqCst),
    );

    let core = watching(&tree);

    assert_eq!(
        found(&core, "cloud"),
        [
            folder(tree.at("Cloud Photos")),
            file(tree.at("cloud report.pdf")),
        ]
    );
    assert_eq!(found(&core, "notes"), [file(tree.at("local notes.txt"))]);
    assert_eq!(
        (
            cloud::DATA_FETCHES.load(Ordering::SeqCst),
            cloud::LISTING_FETCHES.load(Ordering::SeqCst),
        ),
        before,
        "indexing fetched: {:?}",
        cloud::fetched()
    );

    // The count is real: listing the cloud folder directly asks for its listing.
    let _ = std::fs::read_dir(tree.at("Cloud Photos")).map(|entries| entries.count());
    assert!(
        cloud::LISTING_FETCHES.load(Ordering::SeqCst) > before.1,
        "listing the cloud folder fetched nothing, so the counts prove nothing"
    );
    drop(core);
    drop(root);
}
