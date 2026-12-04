//! Whether first-run setup is due on this computer.
//!
//! Finishing setup is recorded in a file of its own in the data folder, never
//! in `settings.toml`: the questions setup asks include access to folders,
//! which each computer grants for itself, so a settings file copied to another
//! computer must still lead to setup there. Until the record is written, setup
//! is due, including for an install made before setup existed, and after
//! quitting it midway.

use std::fs;
use std::io;
use std::path::Path;

/// The record's name in the data folder.
const FILE_NAME: &str = "setup-finished";
/// The name it is written under before it is renamed into place.
const TEMPORARY_NAME: &str = "setup-finished.tmp";
/// What the record says, for whoever opens the data folder.
const TEXT: &str = "Ferrolight's first-run setup was finished on this computer.\n\
Delete this file to go through setup again the next time Ferrolight starts.\n";

/// Whether first-run setup is still to be gone through with the data folder
/// `directory`: true until [`finish_setup`] has recorded it there, and when
/// the record cannot be read, since asking again is harmless.
pub fn setup_due(directory: &Path) -> bool {
    !directory.join(FILE_NAME).is_file()
}

/// Records in the data folder `directory`, making it if need be, that
/// first-run setup was finished, so [`setup_due`] is false from now on.
/// Finishing it again changes nothing.
pub fn finish_setup(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let temporary = directory.join(TEMPORARY_NAME);
    fs::write(&temporary, TEXT)?;
    fs::rename(&temporary, directory.join(FILE_NAME))
}
