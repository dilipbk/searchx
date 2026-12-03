//! The exchange-rate cache: the rates the app last downloaded, kept in the data
//! directory, and when a new download is due.
//!
//! The core does no networking. The app asks whether a refresh is due, fetches
//! [`EXCHANGE_RATES_URL`] itself and hands the response's bytes to
//! [`ExchangeRateCache::accept`].
//!
//! # The saved file
//!
//! `exchange-rates.txt` in the data directory: a first line `fetched ` and the
//! moment the response was fetched (`fetched 2026-12-03T04:35:59Z`), then the
//! response exactly as the source sent it. It is written beside its final name
//! and renamed over it, so a crash never leaves half a file under that name. A
//! file that does not read back whole is ignored, as if none were saved.

use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use jiff::{SignedDuration, Timestamp};

use crate::{source, ExchangeRates};

/// The saved rates' file name in the data directory.
const FILE_NAME: &str = "exchange-rates.txt";
const TEMPORARY_NAME: &str = "exchange-rates.txt.tmp";
/// What the saved file's first line starts with, before the fetch time.
const FETCHED: &str = "fetched ";

/// Where the app downloads the exchange rates: every currency's rate against
/// the euro, from central banks and other official sources, blended by
/// Frankfurter, with no key and nothing about the person in the request. A
/// response from here is what [`ExchangeRateCache::accept`] reads. Frankfurter's
/// terms: its blended rates are its own calculation, free for any use, with
/// credit appreciated but not required; answers credit it in their note.
pub const EXCHANGE_RATES_URL: &str = "https://api.frankfurter.dev/v2/rates?base=EUR";

/// How long downloaded rates are used before a refresh is due: the source's
/// rates change once or a few times a day.
pub const REFRESH_AFTER: SignedDuration = SignedDuration::from_hours(24);

/// The exchange rates kept in one data directory, and when they were fetched.
#[derive(Debug)]
pub struct ExchangeRateCache {
    directory: PathBuf,
    held: Option<Held>,
}

#[derive(Debug)]
struct Held {
    rates: ExchangeRates,
    fetched_at: Timestamp,
}

impl ExchangeRateCache {
    /// The cache kept in `data_dir`, holding the rates last saved there, if any
    /// read back whole. Nothing is created until rates are accepted.
    pub fn open(data_dir: &Path) -> ExchangeRateCache {
        ExchangeRateCache {
            held: load(&data_dir.join(FILE_NAME)),
            directory: data_dir.to_path_buf(),
        }
    }

    /// The rates held, if any.
    pub fn rates(&self) -> Option<&ExchangeRates> {
        self.held.as_ref().map(|held| &held.rates)
    }

    /// Whether the app should download the rates at `now`: when none are held,
    /// or the ones held were fetched more than [`REFRESH_AFTER`] before `now`.
    /// Rates fetched more than that after `now` are due too: the clock was wrong
    /// when they were fetched, or is now.
    pub fn refresh_due(&self, now: Timestamp) -> bool {
        match &self.held {
            None => true,
            Some(held) => now.duration_since(held.fetched_at).abs() > REFRESH_AFTER,
        }
    }

    /// Takes the body of a response from [`EXCHANGE_RATES_URL`], fetched at
    /// `fetched_at`, saves it in the data directory (created if missing) and
    /// holds its rates from then on.
    ///
    /// # Errors
    ///
    /// If the bytes are not such a response, or they could not be saved. Either
    /// way the rates held before are kept, in memory and on disk.
    pub fn accept(&mut self, response: &[u8], fetched_at: Timestamp) -> Result<(), RatesRefused> {
        let rates = source::exchange_rates(response).ok_or(RatesRefused::NotUnderstood)?;
        let mut file = format!("{FETCHED}{fetched_at}\n").into_bytes();
        file.extend_from_slice(response);
        write(&self.directory, &file).map_err(RatesRefused::NotSaved)?;
        self.held = Some(Held { rates, fetched_at });
        Ok(())
    }
}

/// The rates saved at `path`, if the file reads back whole.
fn load(path: &Path) -> Option<Held> {
    let file = fs::read(path).ok()?;
    let newline = file.iter().position(|&byte| byte == b'\n')?;
    let first_line = std::str::from_utf8(&file[..newline]).ok()?;
    let fetched_at = first_line.strip_prefix(FETCHED)?.parse().ok()?;
    let rates = source::exchange_rates(&file[newline + 1..])?;
    Some(Held { rates, fetched_at })
}

/// Writes `bytes` as the saved rates in `directory`, replacing any before them at once.
fn write(directory: &Path, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let temporary = directory.join(TEMPORARY_NAME);
    {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(&temporary, directory.join(FILE_NAME))
}

/// Why [`ExchangeRateCache::accept`] kept the rates it held before.
#[derive(Debug)]
pub enum RatesRefused {
    /// The bytes are not a response from the source.
    NotUnderstood,
    /// The rates could not be written to the data directory.
    NotSaved(io::Error),
}

impl fmt::Display for RatesRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RatesRefused::NotUnderstood => {
                f.write_str("not a response from the exchange-rate source")
            }
            RatesRefused::NotSaved(error) => {
                write!(f, "could not save the exchange rates: {error}")
            }
        }
    }
}

impl Error for RatesRefused {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            RatesRefused::NotUnderstood => None,
            RatesRefused::NotSaved(error) => Some(error),
        }
    }
}
