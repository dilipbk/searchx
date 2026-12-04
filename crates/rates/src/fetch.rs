//! HTTP fetching (the `fetch` feature).

use crate::{Error, RateCache, RefreshPolicy, Refreshed, Source, refresh_with};
use std::time::{Duration, SystemTime};

/// Timeout for the whole request.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Upper bound on the response body. The daily feed is about 2 KB.
const MAX_BODY: u64 = 256 * 1024;

/// Downloads the ECB daily feed and returns the XML body. Blocking: call it
/// from a background thread, never from the UI thread.
///
/// Uses the proxy from `HTTPS_PROXY` (and the Windows system proxy) and the
/// operating system's certificate store.
pub fn fetch_ecb_daily(timeout: Duration) -> Result<String, Error> {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .tls_config(tls)
        .user_agent(concat!("searchx/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut response = agent
        .get(Source::Ecb.url())
        .call()
        .map_err(|err| Error::Fetch(err.to_string()))?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_string()
        .map_err(|err| Error::Fetch(err.to_string()))
}

/// [`refresh_with`] using [`fetch_ecb_daily`] and the current time. Blocking.
pub fn refresh(cache: &RateCache, policy: &RefreshPolicy) -> Result<Refreshed, Error> {
    refresh_with(cache, policy, SystemTime::now(), || {
        fetch_ecb_daily(DEFAULT_TIMEOUT)
    })
}
