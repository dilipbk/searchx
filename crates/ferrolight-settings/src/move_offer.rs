//! Whether the app may offer to move itself to the computer's applications
//! folder.
//!
//! Turning the offer down is recorded in a file of its own in the data folder,
//! never in `settings.toml`: where the app is kept is this computer's own
//! affair, so a settings file copied to another computer must not answer for
//! it. The record names the version that was turned down, so each version
//! offers at most once: an update is when a second copy appears.

use std::fs;
use std::io;
use std::path::Path;

/// The record's name in the data folder.
const FILE_NAME: &str = "move-declined";
/// The name it is written under before it is renamed into place.
const TEMPORARY_NAME: &str = "move-declined.tmp";
/// What the record says after the version, for whoever opens the data folder.
const TEXT: &str = "This version of Ferrolight offered to move to the applications folder, and was told not now.\n\
Delete this file to be asked again the next time Ferrolight starts outside it.\n";

/// Whether `version` of the app may offer to move, with the data folder
/// `directory`: true unless [`decline_move_offer`] last recorded that same
/// version there, and when the record cannot be read, since asking again is
/// harmless.
pub fn move_offer_due(directory: &Path, version: &str) -> bool {
    fs::read_to_string(directory.join(FILE_NAME))
        .map_or(true, |record| record.lines().next() != Some(version))
}

/// Records in the data folder `directory`, making it if need be, that the
/// offer was turned down for `version`, so [`move_offer_due`] is false for it
/// from now on.
pub fn decline_move_offer(directory: &Path, version: &str) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let temporary = directory.join(TEMPORARY_NAME);
    fs::write(&temporary, format!("{version}\n{TEXT}"))?;
    fs::rename(&temporary, directory.join(FILE_NAME))
}
