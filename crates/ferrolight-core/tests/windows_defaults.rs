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

    /// The file a cloud folder's listing brings, when its listing is fetched.
    pub const LISTED_FILE: &str = "beach.jpg";

    /// What makes a placeholder named `name` (NUL-terminated, and outliving
    /// the result): a file of `size` bytes, none of them on the computer, or
    /// a folder; with more `flags` (`CF_PLACEHOLDER_CREATE_FLAG_*`).
    fn create_info(
        name: &[u16],
        is_folder: bool,
        size: i64,
        flags: CF_PLACEHOLDER_CREATE_FLAGS,
    ) -> CF_PLACEHOLDER_CREATE_INFO {
        const IDENTITY: &[u8] = b"id";
        CF_PLACEHOLDER_CREATE_INFO {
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
            FileIdentity: IDENTITY.as_ptr().cast(),
            FileIdentityLength: IDENTITY.len() as u32,
            Flags: CF_PLACEHOLDER_CREATE_FLAG_MARK_IN_SYNC | flags,
            Result: 0,
            CreateUsn: 0,
        }
    }

    unsafe extern "system" fn fetch_placeholders(
        info: *const CF_CALLBACK_INFO,
        _parameters: *const CF_CALLBACK_PARAMETERS,
    ) {
        note("listing", info);
        // Answered with the one file the folder holds in the cloud, and
        // nothing more to list, so a listing that asked goes on.
        let name = wide(Path::new(LISTED_FILE));
        let mut placeholder = create_info(&name, false, 1_000, 0);
        // SAFETY: the operation is built from the callback's own keys, and
        // `placeholder` and the name it points to outlive the call.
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
                        PlaceholderTotalCount: 1,
                        PlaceholderArray: &mut placeholder,
                        PlaceholderCount: 1,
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
        /// [`LISTED_FILE`] is what that listing brings.
        pub fn placeholder(&self, relative: &str, name: &str, is_folder: bool, size: i64) {
            self.placeholder_with(relative, name, is_folder, size, 0);
        }

        /// As [`Self::placeholder`], with more `flags` (`CF_PLACEHOLDER_CREATE_FLAG_*`):
        /// a folder made with `CF_PLACEHOLDER_CREATE_FLAG_DISABLE_ON_DEMAND_POPULATION`
        /// has its whole listing on the computer, and is never fetched.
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
            let mut info = create_info(&name, is_folder, size, flags);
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

/// How the sync app run by [`cloud_sync_app`] sets up its sync root.
#[derive(Clone, Copy)]
enum Cloud {
    /// As a sync app that fetches a folder's listing when it is first listed:
    /// `cloud report.pdf`, and `Cloud Photos`, whose listing is not on the
    /// computer yet and brings [`cloud::LISTED_FILE`] when fetched.
    ListingsFetched,
    /// As OneDrive and Microsoft's sample sync app keep every name on the
    /// computer, so that no listing is ever fetched: `cloud report.pdf`, and
    /// `Cloud Photos` holding [`cloud::LISTED_FILE`], whose data is not on
    /// the computer.
    EveryNameKept,
}

/// Run by [`SyncApp::start`] as a process of its own, as the sync app: makes
/// a sync root at the folder `FERROLIGHT_CLOUD_ROOT` names, set up as
/// `FERROLIGHT_CLOUD_KEEPS` says (`every-name` for [`Cloud::EveryNameKept`],
/// else [`Cloud::ListingsFetched`]), writes "ready" (or why it could not) to
/// the log `FERROLIGHT_CLOUD_LOG` names with ".ready" added, writes each
/// fetch to the log, and ends once a file of that name with ".done" added
/// appears.
#[test]
#[ignore = "run by the cloud tests"]
fn cloud_sync_app() {
    use windows_sys::Win32::Storage::CloudFilters::*;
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
    let every_name = std::env::var("FERROLIGHT_CLOUD_KEEPS").as_deref() == Ok("every-name");
    cloud::log_to(&log);
    let population = if every_name {
        CF_POPULATION_POLICY_ALWAYS_FULL
    } else {
        CF_POPULATION_POLICY_FULL
    };
    let sync_root = match cloud::SyncRoot::new(&root, population) {
        Ok(sync_root) => sync_root,
        Err(why) => {
            fs::write(&ready, format!("refused: {why}")).unwrap();
            return;
        }
    };
    sync_root.placeholder("", "cloud report.pdf", false, 4_000_000);
    if every_name {
        sync_root.placeholder_with(
            "",
            "Cloud Photos",
            true,
            0,
            CF_PLACEHOLDER_CREATE_FLAG_DISABLE_ON_DEMAND_POPULATION,
        );
        sync_root.placeholder("Cloud Photos", cloud::LISTED_FILE, false, 1_000);
    } else {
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

/// The sync app, run by [`cloud_sync_app`] as a process of its own over a
/// tree, as OneDrive runs apart from the apps that read its files: Windows
/// does not ask a sync app to fetch for what it does itself. Ended when dropped.
struct SyncApp {
    log: std::path::PathBuf,
    done: std::path::PathBuf,
    process: std::process::Child,
}

impl SyncApp {
    /// Starts the sync app over `tree`, set up as `cloud` says. `None` if this
    /// computer refuses a sync root, which CI does not allow.
    fn start(tree: &TempFolder, cloud: Cloud) -> Option<Self> {
        let log = tree.path().with_extension("cloud.log");
        let ready = log.with_extension("ready");
        let done = log.with_extension("done");
        for file in [&log, &ready, &done] {
            let _ = fs::remove_file(file);
        }
        let keeps = match cloud {
            Cloud::ListingsFetched => "listings-fetched",
            Cloud::EveryNameKept => "every-name",
        };
        let process = Command::new(std::env::current_exe().unwrap())
            .args(["cloud_sync_app", "--exact", "--ignored", "--nocapture"])
            .env("FERROLIGHT_CLOUD_ROOT", tree.path())
            .env("FERROLIGHT_CLOUD_LOG", &log)
            .env("FERROLIGHT_CLOUD_KEEPS", keeps)
            .spawn()
            .unwrap();
        let sync_app = Self { log, done, process };
        eventually("the sync app is ready", || ready.exists());
        let answer = fs::read_to_string(&ready).unwrap_or_default();
        if answer != "ready" {
            // CI sets this, so the cloud tests cannot pass there without running.
            assert!(
                std::env::var_os("FERROLIGHT_REQUIRE_CLOUD_FILES").is_none(),
                "a cloud sync root could not be made: {answer}"
            );
            eprintln!("skipped: this computer refused a cloud sync root ({answer})");
            return None;
        }
        Some(sync_app)
    }

    /// What the sync app wrote down: one line per fetch Windows asked it for.
    fn fetches(&self) -> Vec<String> {
        fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl Drop for SyncApp {
    fn drop(&mut self) {
        let _ = fs::write(&self.done, "done");
        let _ = self.process.wait();
    }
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

/// Lists the folder at `path` as another program would, such as Explorer
/// when the person opens it.
fn list_as_another_program(path: &Path) {
    let listed = Command::new("cmd")
        .arg("/C")
        .arg("dir")
        .arg("/B")
        .arg(path)
        .output()
        .unwrap();
    assert!(listed.status.success(), "dir failed: {listed:?}");
}

#[test]
fn cloud_files_are_indexed_by_name_and_nothing_is_fetched() {
    let tree = TempFolder::new("cloud");
    let Some(sync_app) = SyncApp::start(&tree, Cloud::ListingsFetched) else {
        return;
    };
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
        sync_app.fetches(),
        Vec::<String>::new(),
        "indexing fetched something"
    );
}

#[test]
fn the_files_in_a_cloud_folder_are_found_once_another_program_has_its_listing_fetched() {
    let tree = TempFolder::new("cloudlisted");
    let Some(sync_app) = SyncApp::start(&tree, Cloud::ListingsFetched) else {
        return;
    };
    let core = watching(&tree);
    assert_eq!(found(&core, "beach"), []);

    list_as_another_program(&tree.at("Cloud Photos"));
    // The log is real: listing the cloud folder made Windows ask for its listing.
    eventually("the cloud folder's listing is fetched", || {
        sync_app
            .fetches()
            .iter()
            .any(|line| line.starts_with("listing"))
    });

    eventually_found(
        &core,
        "beach",
        &[file(
            tree.at(&format!("Cloud Photos/{}", cloud::LISTED_FILE)),
        )],
    );
    assert_eq!(
        sync_app.fetches().len(),
        1,
        "indexing fetched something: {:?}",
        sync_app.fetches()
    );
}

#[test]
fn the_files_in_a_cloud_folder_are_indexed_when_the_sync_app_keeps_every_name() {
    let tree = TempFolder::new("cloudeverything");
    let Some(sync_app) = SyncApp::start(&tree, Cloud::EveryNameKept) else {
        return;
    };
    eprintln!("as listed: {:?}", listed_attributes(tree.path()));

    let core = watching(&tree);

    assert_eq!(
        found(&core, "beach"),
        [file(
            tree.at(&format!("Cloud Photos/{}", cloud::LISTED_FILE))
        )]
    );
    assert_eq!(found(&core, "report"), [file(tree.at("cloud report.pdf"))]);
    assert_eq!(
        sync_app.fetches(),
        Vec::<String>::new(),
        "indexing fetched something"
    );
}

// TEMPORARY stress run, removed before review.
#[test]
fn zz_stress_listing_arrives() {
    for round in 0..10 {
        let started = std::time::Instant::now();
        let tree = TempFolder::new(&format!("cloudstress{round}"));
        let Some(sync_app) = SyncApp::start(&tree, Cloud::ListingsFetched) else {
            return;
        };
        let core = watching(&tree);
        assert_eq!(found(&core, "beach"), []);
        list_as_another_program(&tree.at("Cloud Photos"));
        eventually_found(
            &core,
            "beach",
            &[file(
                tree.at(&format!("Cloud Photos/{}", cloud::LISTED_FILE)),
            )],
        );
        assert_eq!(sync_app.fetches().len(), 1, "{:?}", sync_app.fetches());
        eprintln!("round {round}: {:?}", started.elapsed());
    }
}
