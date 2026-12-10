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

#[test]
fn a_folder_named_appdata_deeper_in_is_read_like_any_other() {
    // #89: only the AppData directly inside the indexed folder is the one
    // Windows keeps apps' data in.
    let tree = TempFolder::new("appdatadeeper");
    tree.file("Documents/Projects/mobile/appdata/schema.json");
    tree.file("Documents/Projects/web/AppData/needle.txt");
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "schema"),
        [file(
            tree.at("Documents/Projects/mobile/appdata/schema.json")
        )]
    );
    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("Documents/Projects/web/AppData/needle.txt"))]
    );
}

#[test]
fn a_folder_named_appdata_made_deeper_in_while_watching_is_followed_inside() {
    let tree = TempFolder::new("appdatadeeperwatch");
    tree.file("Documents/old.txt");
    let core = watching(&tree);

    tree.file("Documents/app/AppData/fresh one.json");

    eventually_found(
        &core,
        "fresh",
        &[file(tree.at("Documents/app/AppData/fresh one.json"))],
    );
}

#[test]
fn a_dotfile_windows_marks_hidden_is_found_by_a_query_starting_with_a_dot() {
    // #100: Git for Windows, with core.hideDotFiles, marks its dotfiles Hidden.
    let tree = TempFolder::new("hiddendotfiles");
    marked_file(&tree, ".gitconfig", FILE_ATTRIBUTE_HIDDEN);
    marked_file(&tree, "Projects/app/.gitignore", FILE_ATTRIBUTE_HIDDEN);
    // Hidden and System together still leave a file out, whatever its name.
    marked_file(
        &tree,
        ".system note",
        FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM,
    );
    let core = indexing(&tree);

    assert_eq!(
        found(&core, ".git"),
        [
            file(tree.at(".gitconfig")),
            file(tree.at("Projects/app/.gitignore")),
        ]
    );
    // Shown only when the Query starts with a dot, like any other dotfile.
    assert_eq!(found(&core, "gitconfig"), []);
    assert_eq!(found(&core, ".system"), []);
}

#[test]
fn a_dotfile_marked_hidden_while_watching_is_still_found_by_a_dot_query() {
    let tree = TempFolder::new("hiddendotfilelater");
    tree.file(".npmrc");
    tree.file("Projects/.editorconfig");
    let core = watching(&tree);

    mark(&tree.at(".npmrc"), FILE_ATTRIBUTE_HIDDEN);
    mark(&tree.at("Projects/.editorconfig"), FILE_ATTRIBUTE_HIDDEN);
    marked_file(&tree, ".fresh rc", FILE_ATTRIBUTE_HIDDEN);

    eventually_found(&core, ".fresh", &[file(tree.at(".fresh rc"))]);
    assert_eq!(found(&core, ".npmrc"), [file(tree.at(".npmrc"))]);
    assert_eq!(
        found(&core, ".editorconfig"),
        [file(tree.at("Projects/.editorconfig"))]
    );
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
/// writing down every time Windows asks it to fetch something. Windows does
/// not ask a sync app to fetch for what it does itself, so the sync root is
/// run by another process (this test program again, running
/// [`cloud_sync_app`]), as OneDrive runs apart from the apps that read its files.
mod cloud {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use windows_sys::Win32::Storage::CloudFilters::*;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL, FILE_BASIC_INFO,
    };

    use super::wide;

    /// Where each fetch Windows asks for is written, a line each, as it is asked.
    static LOG: Mutex<Option<PathBuf>> = Mutex::new(None);

    /// Sets the file each fetch is written to.
    pub fn log_to(path: &Path) {
        *LOG.lock().unwrap() = Some(path.to_path_buf());
    }

    fn note(kind: &str, info: *const CF_CALLBACK_INFO) {
        // SAFETY: Windows passes a valid CF_CALLBACK_INFO with a NUL-terminated path.
        let path = unsafe {
            let path = (*info).NormalizedPath;
            let len = (0..).take_while(|&i| *path.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(path, len))
        };
        if let Some(log) = LOG.lock().unwrap().as_ref() {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(log)
            {
                let _ = writeln!(file, "{kind} {path}");
            }
        }
    }

    unsafe extern "system" fn fetch_data(
        info: *const CF_CALLBACK_INFO,
        _parameters: *const CF_CALLBACK_PARAMETERS,
    ) {
        note("data", info);
        // Left unanswered: whoever asked fails after Windows' timeout.
    }

    unsafe extern "system" fn fetch_placeholders(
        info: *const CF_CALLBACK_INFO,
        _parameters: *const CF_CALLBACK_PARAMETERS,
    ) {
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
        pub fn new(path: &Path, population: CF_POPULATION_POLICY_PRIMARY) -> Result<Self, String> {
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
                    Primary: population,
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
            self.placeholder_with(relative, name, is_folder, size, 0);
        }

        /// As [`Self::placeholder`], with more `flags` (`CF_PLACEHOLDER_CREATE_FLAG_*`).
        pub fn placeholder_with(
            &self,
            relative: &str,
            name: &str,
            is_folder: bool,
            size: i64,
            flags: CF_PLACEHOLDER_CREATE_FLAGS,
        ) {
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
                Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC | flags,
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

/// Run by [`cloud_files_are_indexed_by_name_and_nothing_is_fetched`] as a
/// process of its own, as the sync app: makes a sync root at the folder
/// `FERROLIGHT_CLOUD_ROOT` names, with a file and a folder whose contents are
/// not on the computer, writes "ready" (or why it could not) to the log
/// `FERROLIGHT_CLOUD_LOG` names with ".ready" added, writes each fetch to the
/// log, and ends once a file of that name with ".done" added appears.
#[test]
#[ignore = "run by cloud_files_are_indexed_by_name_and_nothing_is_fetched"]
fn cloud_sync_app() {
    let (Some(root), Some(log)) = (
        std::env::var_os("FERROLIGHT_CLOUD_ROOT"),
        std::env::var_os("FERROLIGHT_CLOUD_LOG"),
    ) else {
        return;
    };
    let (root, log) = (
        std::path::PathBuf::from(root),
        std::path::PathBuf::from(log),
    );
    let ready = log.with_extension("ready");
    cloud::log_to(&log);
    use windows_sys::Win32::Storage::CloudFilters::*;
    let population = match std::env::var("FERROLIGHT_CLOUD_POPULATION").as_deref() {
        Ok("always") => CF_POPULATION_POLICY_ALWAYS_FULL,
        Ok("partial") => CF_POPULATION_POLICY_PARTIAL,
        _ => CF_POPULATION_POLICY_FULL,
    };
    let sync_root = match cloud::SyncRoot::new(&root, population) {
        Ok(sync_root) => sync_root,
        Err(why) => {
            fs::write(&ready, format!("refused: {why}")).unwrap();
            return;
        }
    };
    if std::env::var("FERROLIGHT_CLOUD_LAYOUT").as_deref() == Ok("probe") {
        // Under "always full" every folder must be made with its contents.
        let unfilled = if population == CF_POPULATION_POLICY_ALWAYS_FULL {
            CF_PLACEHOLDER_CREATE_FLAG_DISABLE_ON_DEMAND_POPULATION
        } else {
            0
        };
        sync_root.placeholder("", "report.pdf", false, 4_000_000);
        sync_root.placeholder_with("", "Unfilled", true, 0, unfilled);
        sync_root.placeholder_with(
            "",
            "Filled",
            true,
            0,
            CF_PLACEHOLDER_CREATE_FLAG_DISABLE_ON_DEMAND_POPULATION,
        );
        sync_root.placeholder("Filled", "inside.jpg", false, 1000);
        sync_root.placeholder_with("", "Partly", true, 0, unfilled);
        sync_root.placeholder("Partly", "beach.jpg", false, 1000);
    } else {
        sync_root.placeholder("", "cloud report.pdf", false, 4_000_000);
        sync_root.placeholder("", "Cloud Photos", true, 0);
    }
    fs::write(&ready, "ready").unwrap();
    let done = log.with_extension("done");
    let started = std::time::Instant::now();
    while !done.exists() && started.elapsed() < std::time::Duration::from_secs(120) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(sync_root);
}

/// What the sync app wrote down: one line per fetch Windows asked it for.
fn fetches(log: &Path) -> Vec<String> {
    fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// The Windows attributes of each entry in the folder at `path`, as its listing gives them, for the report.
fn listed_attributes(path: &Path) -> Vec<String> {
    use std::os::windows::fs::MetadataExt;
    fs::read_dir(path)
        .unwrap()
        .flatten()
        .map(|entry| {
            let attributes = entry
                .metadata()
                .map_or(0, |metadata| metadata.file_attributes());
            format!("{} {attributes:#x}", entry.file_name().to_string_lossy())
        })
        .collect()
}

#[test]
fn cloud_files_are_indexed_by_name_and_nothing_is_fetched() {
    let tree = TempFolder::new("cloud");
    let log = std::env::temp_dir().join(format!("ferrolight-cloud-{}.log", std::process::id()));
    let ready = log.with_extension("ready");
    let done = log.with_extension("done");
    for file in [&log, &ready, &done] {
        let _ = fs::remove_file(file);
    }
    let mut sync_app = Command::new(std::env::current_exe().unwrap())
        .args(["cloud_sync_app", "--exact", "--ignored", "--nocapture"])
        .env("FERROLIGHT_CLOUD_ROOT", tree.path())
        .env("FERROLIGHT_CLOUD_LOG", &log)
        .spawn()
        .unwrap();
    /// Ends the sync app however the test ends.
    struct Done<'a>(&'a Path, &'a mut std::process::Child);
    impl Drop for Done<'_> {
        fn drop(&mut self) {
            let _ = fs::write(self.0, "done");
            let _ = self.1.wait();
        }
    }
    let _done = Done(&done, &mut sync_app);
    eventually("the sync app is ready", || ready.exists());
    let answer = fs::read_to_string(&ready).unwrap_or_default();
    if answer != "ready" {
        // CI sets this, so the test cannot pass there without running.
        assert!(
            std::env::var_os("FERROLIGHT_REQUIRE_CLOUD_FILES").is_none(),
            "a cloud sync root could not be made: {answer}"
        );
        eprintln!("skipped: this computer refused a cloud sync root ({answer})");
        return;
    }
    tree.file("local notes.txt");
    eprintln!("as listed: {:?}", listed_attributes(tree.path()));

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
        fetches(&log),
        Vec::<String>::new(),
        "indexing fetched something"
    );

    // The log is real: another program listing the cloud folder makes Windows ask for its listing.
    let listed = Command::new("cmd")
        .arg("/C")
        .arg("dir")
        .arg("/B")
        .arg(tree.at("Cloud Photos"))
        .output()
        .unwrap();
    eventually("listing the cloud folder fetches its listing", || {
        fetches(&log).iter().any(|line| line.starts_with("listing"))
    });
    drop(core);
    let _ = listed;
}

// ---- PROBE (temporary, removed before review): what listing a cloud folder fetches ----

/// A sync app run as its own process over `tree`, ended when dropped.
struct SyncApp {
    log: std::path::PathBuf,
    done: std::path::PathBuf,
    child: std::process::Child,
}

impl Drop for SyncApp {
    fn drop(&mut self) {
        let _ = fs::write(&self.done, "done");
        let _ = self.child.wait();
    }
}

fn start_sync_app(
    tree: &TempFolder,
    tag: &str,
    population: &str,
    layout: &str,
) -> Result<SyncApp, String> {
    let log =
        std::env::temp_dir().join(format!("ferrolight-probe-{}-{tag}.log", std::process::id()));
    let ready = log.with_extension("ready");
    let done = log.with_extension("done");
    for file in [&log, &ready, &done] {
        let _ = fs::remove_file(file);
    }
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["cloud_sync_app", "--exact", "--ignored", "--nocapture"])
        .env("FERROLIGHT_CLOUD_ROOT", tree.path())
        .env("FERROLIGHT_CLOUD_LOG", &log)
        .env("FERROLIGHT_CLOUD_POPULATION", population)
        .env("FERROLIGHT_CLOUD_LAYOUT", layout)
        .spawn()
        .unwrap();
    let mut app = SyncApp { log, done, child };
    let started = std::time::Instant::now();
    while !ready.exists() {
        if started.elapsed() > std::time::Duration::from_secs(15) {
            return Err("never ready".into());
        }
        if let Ok(Some(status)) = app.child.try_wait() {
            return Err(format!("the sync app ended: {status}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let answer = fs::read_to_string(&ready).unwrap_or_default();
    if answer != "ready" {
        return Err(answer);
    }
    Ok(app)
}

fn expose() {
    use windows_sys::Wdk::Storage::FileSystem::RtlSetThreadPlaceholderCompatibilityMode;
    unsafe {
        RtlSetThreadPlaceholderCompatibilityMode(2);
    }
}

/// Names and attributes as FindFirstFileExW lists the folder at `path`.
fn list_find(path: &Path) -> Result<Vec<String>, String> {
    use windows_sys::Win32::Foundation::{GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::*;
    expose();
    let pattern = wide(&path.join("*"));
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let mut out = Vec::new();
    unsafe {
        let handle = FindFirstFileExW(
            pattern.as_ptr(),
            FindExInfoBasic,
            (&mut data as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            std::ptr::null(),
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(format!("FindFirstFileExW error {}", GetLastError()));
        }
        loop {
            let len = data.cFileName.iter().position(|&c| c == 0).unwrap_or(260);
            let name = String::from_utf16_lossy(&data.cFileName[..len]);
            if name != "." && name != ".." {
                out.push(format!("{name}={:#x}", data.dwFileAttributes));
            }
            if FindNextFileW(handle, &mut data) == 0 {
                break;
            }
        }
        FindClose(handle);
    }
    Ok(out)
}

/// Names and attributes listed from a handle to the folder at `path` opened
/// with FILE_FLAG_OPEN_NO_RECALL.
fn list_no_recall(path: &Path) -> Result<Vec<String>, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::*;
    expose();
    let wide_path = wide(path);
    let mut out = Vec::new();
    unsafe {
        let handle = CreateFileW(
            wide_path.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_NO_RECALL,
            std::ptr::null_mut(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(format!("CreateFileW error {}", GetLastError()));
        }
        let mut buffer = vec![0u64; 8192];
        let mut class = FileFullDirectoryRestartInfo;
        loop {
            let ok = GetFileInformationByHandleEx(
                handle,
                class,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
            );
            class = FileFullDirectoryInfo;
            if ok == 0 {
                let error = GetLastError();
                if error != 18 {
                    out.push(format!("(GetFileInformationByHandleEx error {error})"));
                }
                break;
            }
            let base = buffer.as_ptr().cast::<u8>();
            let mut offset = 0usize;
            loop {
                let entry = base.add(offset).cast::<FILE_FULL_DIR_INFO>();
                let info = std::ptr::read_unaligned(entry);
                let name_ptr = base
                    .add(offset + std::mem::offset_of!(FILE_FULL_DIR_INFO, FileName))
                    .cast::<u16>();
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(
                    name_ptr,
                    info.FileNameLength as usize / 2,
                ));
                if name != "." && name != ".." {
                    out.push(format!("{name}={:#x}", info.FileAttributes));
                }
                if info.NextEntryOffset == 0 {
                    break;
                }
                offset += info.NextEntryOffset as usize;
            }
        }
        CloseHandle(handle);
    }
    Ok(out)
}

#[test]
fn zz_probe_cloud_listing() {
    let mut report = String::new();
    for population in ["full", "partial", "always"] {
        // Run A: what each way of listing shows and fetches.
        let tree = TempFolder::new(&format!("probe-a-{population}"));
        let app = match start_sync_app(&tree, &format!("a-{population}"), population, "probe") {
            Ok(app) => app,
            Err(why) => {
                report += &format!("\n[{population}] refused: {why}\n");
                continue;
            }
        };
        report += &format!("\n[{population}]\n");
        let mut seen = 0usize;
        let mut step = |label: &str, result: Result<Vec<String>, String>, report: &mut String| {
            let lines = fetches(&app.log);
            let new: Vec<String> = lines[seen.min(lines.len())..].to_vec();
            seen = lines.len();
            let line = format!("  {label}: {result:?}\n      fetches: {new:?}\n");
            eprint!("{line}");
            *report += &line;
        };
        step("root find", list_find(tree.path()), &mut report);
        step("Filled find", list_find(&tree.at("Filled")), &mut report);
        step(
            "Unfilled no-recall",
            list_no_recall(&tree.at("Unfilled")),
            &mut report,
        );
        step(
            "Partly no-recall",
            list_no_recall(&tree.at("Partly")),
            &mut report,
        );
        step("Partly find", list_find(&tree.at("Partly")), &mut report);
        step(
            "Unfilled find",
            list_find(&tree.at("Unfilled")),
            &mut report,
        );
        step("root find again", list_find(tree.path()), &mut report);
        drop(app);

        // Run B: what the core indexes, and what that fetches.
        let tree = TempFolder::new(&format!("probe-b-{population}"));
        let app = match start_sync_app(&tree, &format!("b-{population}"), population, "probe") {
            Ok(app) => app,
            Err(why) => {
                report += &format!("  core [{population}]: refused: {why}\n");
                continue;
            }
        };
        let core = watching(&tree);
        report += &format!(
            "  core [{population}]: beach={:?} inside={:?} Unfilled={:?}\n      fetches: {:?}\n",
            found(&core, "beach").len(),
            found(&core, "inside").len(),
            found(&core, "Unfilled").len(),
            fetches(&app.log)
        );
        drop(core);
        drop(app);
    }
    panic!("PROBE REPORT (expected failure){report}");
}
