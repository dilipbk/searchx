//! Exchange rates for the searchx calculator.
//!
//! The default source is the European Central Bank's daily euro reference
//! rates (`eurofxref-daily.xml`): no key, no cost, about 30 currencies,
//! published around 16:00 CET on working days. The ECB's terms allow free
//! reuse provided the ECB is cited as the source, and derived figures (such as
//! a USD → GBP cross rate) are marked as calculated. [`RateTable::attribution`]
//! gives a line the UI can show for that. See the research addendum, section
//! C10, for the comparison with other sources.
//!
//! The pieces:
//!
//! - [`RateTable`]: one published set of rates, parsed from the ECB XML.
//! - [`SharedRates`]: the current table, shared between the background
//!   refresher and the calculator, which only ever reads it. Typing never
//!   waits for the network.
//! - [`RateCache`] and [`RefreshPolicy`]: keep the last table on disk and
//!   decide when to fetch again.
//! - [`refresh_with`] (and `refresh`, with the `fetch` feature): load the
//!   cache, fetch if due, and fall back to the cached table when offline.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(feature = "fetch")]
mod fetch;
#[cfg(feature = "fetch")]
pub use fetch::{DEFAULT_TIMEOUT, fetch_ecb_daily, refresh};

/// Where a [`RateTable`] came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// ECB euro foreign exchange reference rates.
    Ecb,
}

impl Source {
    /// The publisher's name, for attribution.
    pub fn name(self) -> &'static str {
        match self {
            Source::Ecb => "European Central Bank",
        }
    }

    /// The URL the rates are fetched from.
    pub fn url(self) -> &'static str {
        match self {
            Source::Ecb => "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml",
        }
    }

    /// The currency every rate is quoted against.
    pub fn base(self) -> &'static str {
        match self {
            Source::Ecb => "EUR",
        }
    }

    fn cache_id(self) -> &'static str {
        match self {
            Source::Ecb => "ecb",
        }
    }

    fn from_cache_id(id: &str) -> Option<Self> {
        match id {
            "ecb" => Some(Source::Ecb),
            _ => None,
        }
    }
}

/// Errors from parsing, caching or fetching rates.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// The ECB XML or the cache file was not in the expected format.
    Parse(String),
    /// Reading or writing the cache file failed.
    Io(std::io::Error),
    /// The HTTP request failed.
    Fetch(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse(msg) => write!(f, "could not parse exchange rates: {msg}"),
            Error::Io(err) => write!(f, "exchange rate cache: {err}"),
            Error::Fetch(msg) => write!(f, "could not fetch exchange rates: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::Io(err)
    }
}

/// One published set of exchange rates.
#[derive(Debug, Clone, PartialEq)]
pub struct RateTable {
    source: Source,
    date: String,
    fetched_at: SystemTime,
    /// Units of each currency per one unit of the base currency. Includes
    /// the base itself at 1.0.
    per_base: BTreeMap<String, f64>,
}

impl RateTable {
    /// Parses the ECB `eurofxref-daily.xml` feed.
    pub fn from_ecb_xml(xml: &str, fetched_at: SystemTime) -> Result<Self, Error> {
        let mut date = None;
        let mut per_base = BTreeMap::new();
        for tag in xml.split("<Cube").skip(1) {
            let tag = tag.split('>').next().unwrap_or_default();
            if let Some(time) = attribute(tag, "time") {
                if !is_iso_date(time) {
                    return Err(Error::Parse(format!("bad date {time:?}")));
                }
                if date.replace(time.to_owned()).is_some() {
                    return Err(Error::Parse("more than one date in the daily feed".into()));
                }
            }
            match (attribute(tag, "currency"), attribute(tag, "rate")) {
                (Some(code), Some(rate)) => {
                    let (code, rate) = parse_rate(code, rate)?;
                    per_base.insert(code, rate);
                }
                (None, None) => {}
                _ => return Err(Error::Parse(format!("incomplete rate entry <Cube{tag}>"))),
            }
        }
        let date = date.ok_or_else(|| Error::Parse("no date found".into()))?;
        if per_base.is_empty() {
            return Err(Error::Parse("no rates found".into()));
        }
        per_base.insert(Source::Ecb.base().to_owned(), 1.0);
        Ok(Self {
            source: Source::Ecb,
            date,
            fetched_at,
            per_base,
        })
    }

    pub fn source(&self) -> Source {
        self.source
    }

    /// The publication date as given by the source, `YYYY-MM-DD`.
    pub fn date(&self) -> &str {
        &self.date
    }

    /// When this table was downloaded.
    pub fn fetched_at(&self) -> SystemTime {
        self.fetched_at
    }

    /// How many units of `currency` one unit of the base currency buys.
    /// `currency` is an ISO 4217 code; lower case is accepted.
    pub fn per_base(&self, currency: &str) -> Option<f64> {
        if currency.bytes().all(|b| b.is_ascii_uppercase()) {
            self.per_base.get(currency).copied()
        } else {
            self.per_base.get(&currency.to_ascii_uppercase()).copied()
        }
    }

    /// The ISO codes in this table, base currency included, sorted.
    pub fn currencies(&self) -> impl Iterator<Item = &str> {
        self.per_base.keys().map(String::as_str)
    }

    /// A line to show next to a converted amount. The ECB requires citing it
    /// as the source and marking derived figures as calculated.
    pub fn attribution(&self) -> String {
        format!(
            "Calculated from {} reference rates of {}",
            self.source.name(),
            self.date
        )
    }

    /// Serialises the table in the cache file format.
    pub fn to_cache_string(&self) -> String {
        let fetched = self
            .fetched_at
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut out = format!(
            "{CACHE_HEADER}\nsource {}\ndate {}\nfetched_at {fetched}\n",
            self.source.cache_id(),
            self.date
        );
        for (code, rate) in &self.per_base {
            // `{}` on f64 prints the shortest string that parses back to the
            // same value, so the round trip is exact.
            out.push_str(&format!("{code} {rate}\n"));
        }
        out
    }

    /// Parses the cache file format written by [`RateTable::to_cache_string`].
    pub fn from_cache_string(text: &str) -> Result<Self, Error> {
        let bad = |msg: &str| Error::Parse(format!("cache: {msg}"));
        let mut lines = text.lines();
        if lines.next() != Some(CACHE_HEADER) {
            return Err(bad("unknown format"));
        }
        let mut field = |name: &str| {
            lines
                .next()
                .and_then(|l| l.strip_prefix(name))
                .and_then(|l| l.strip_prefix(' '))
                .ok_or_else(|| bad(&format!("missing {name}")))
        };
        let source =
            Source::from_cache_id(field("source")?).ok_or_else(|| bad("unknown source"))?;
        let date = field("date")?.to_owned();
        if !is_iso_date(&date) {
            return Err(bad("bad date"));
        }
        let fetched_secs: u64 = field("fetched_at")?
            .parse()
            .map_err(|_| bad("bad fetched_at"))?;
        let mut per_base = BTreeMap::new();
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let (code, rate) = line.split_once(' ').ok_or_else(|| bad("bad rate line"))?;
            let (code, rate) = parse_rate(code, rate)?;
            per_base.insert(code, rate);
        }
        if per_base.get(source.base()) != Some(&1.0) {
            return Err(bad("base currency missing"));
        }
        Ok(Self {
            source,
            date,
            fetched_at: UNIX_EPOCH + Duration::from_secs(fetched_secs),
            per_base,
        })
    }
}

const CACHE_HEADER: &str = "searchx-rates v1";

/// Reads `name='value'` or `name="value"` from the inside of a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(i) = rest.find(name) {
        let before_ok = i == 0 || rest[..i].ends_with(char::is_whitespace);
        let after = rest[i + name.len()..].trim_start();
        if before_ok && let Some(after) = after.strip_prefix('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|q| *q == '\'' || *q == '"')?;
            let value = &after[1..];
            return value.find(quote).map(|end| &value[..end]);
        }
        rest = &rest[i + name.len()..];
    }
    None
}

fn parse_rate(code: &str, rate: &str) -> Result<(String, f64), Error> {
    if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(Error::Parse(format!("bad currency code {code:?}")));
    }
    let value: f64 = rate
        .trim()
        .parse()
        .map_err(|_| Error::Parse(format!("bad rate {rate:?} for {code}")))?;
    if !value.is_finite() || value <= 0.0 {
        return Err(Error::Parse(format!("bad rate {rate:?} for {code}")));
    }
    Ok((code.to_owned(), value))
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// The current rate table, shared between the refresher (which writes) and
/// any number of calculators (which read). Cloning shares the same table.
#[derive(Debug, Clone, Default)]
pub struct SharedRates(Arc<RwLock<Option<Arc<RateTable>>>>);

impl SharedRates {
    pub fn new() -> Self {
        Self::default()
    }

    /// The current table, if one has been loaded.
    pub fn get(&self) -> Option<Arc<RateTable>> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces the current table.
    pub fn set(&self, table: RateTable) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(table));
    }
}

/// The last fetched table, kept in one file.
#[derive(Debug, Clone)]
pub struct RateCache {
    path: PathBuf,
}

impl RateCache {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Returns `Ok(None)` when there is no cache file yet.
    pub fn load(&self) -> Result<Option<RateTable>, Error> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => RateTable::from_cache_string(&text).map(Some),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err.into()),
        }
    }

    /// Writes the table, replacing the file atomically so a crash never
    /// leaves a half-written cache.
    pub fn store(&self, table: &RateTable) -> Result<(), Error> {
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, table.to_cache_string())?;
        std::fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

/// When to fetch again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefreshPolicy {
    /// Fetch again once the cached table was downloaded this long ago. The
    /// ECB publishes once per working day, so a few hours is plenty; the feed
    /// is a 2 KB static file.
    pub refresh_after: Duration,
}

impl Default for RefreshPolicy {
    fn default() -> Self {
        Self {
            refresh_after: Duration::from_secs(6 * 60 * 60),
        }
    }
}

impl RefreshPolicy {
    /// True when `table` is missing or was fetched at least `refresh_after`
    /// ago. A fetch time in the future (clock changed) also counts as due.
    pub fn is_due(&self, table: Option<&RateTable>, now: SystemTime) -> bool {
        match table {
            None => true,
            Some(t) => match now.duration_since(t.fetched_at) {
                Ok(age) => age >= self.refresh_after,
                Err(_) => true,
            },
        }
    }
}

/// What [`refresh_with`] did.
#[derive(Debug)]
pub enum Refreshed {
    /// The cached table was recent enough; nothing was fetched.
    Cached(RateTable),
    /// A new table was fetched. `cache_error` is set if saving it failed; the
    /// table is still good to use.
    Fetched {
        table: RateTable,
        cache_error: Option<Error>,
    },
    /// Fetching failed, so the older cached table is returned with the error.
    Stale { table: RateTable, error: Error },
}

impl Refreshed {
    pub fn table(&self) -> &RateTable {
        match self {
            Refreshed::Cached(table)
            | Refreshed::Fetched { table, .. }
            | Refreshed::Stale { table, .. } => table,
        }
    }

    pub fn into_table(self) -> RateTable {
        match self {
            Refreshed::Cached(table)
            | Refreshed::Fetched { table, .. }
            | Refreshed::Stale { table, .. } => table,
        }
    }
}

/// Loads the cache and, if the policy says so, fetches the ECB feed with
/// `fetch` (which returns the XML body). An unreadable cache counts as
/// missing. Fails only when there is no cached table and fetching fails.
pub fn refresh_with(
    cache: &RateCache,
    policy: &RefreshPolicy,
    now: SystemTime,
    fetch: impl FnOnce() -> Result<String, Error>,
) -> Result<Refreshed, Error> {
    let cached = cache.load().ok().flatten();
    if !policy.is_due(cached.as_ref(), now) {
        return Ok(Refreshed::Cached(cached.expect("not due implies cached")));
    }
    match fetch().and_then(|xml| RateTable::from_ecb_xml(&xml, now)) {
        Ok(table) => {
            let cache_error = cache.store(&table).err();
            Ok(Refreshed::Fetched { table, cache_error })
        }
        Err(error) => match cached {
            Some(table) => Ok(Refreshed::Stale { table, error }),
            None => Err(error),
        },
    }
}
