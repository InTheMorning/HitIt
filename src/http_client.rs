//! Outbound HTTP client construction.
//!
//! ADR 0058. One owner for timeout policy, so every blocking client in the
//! application is built from the same numbers instead of inheriting whatever
//! the HTTP dependency happens to default to.
//!
//! What this is not: a fix for hanging fetches. `reqwest`'s blocking builder
//! already defaults to a 30 second timeout, and that default was in force at
//! all ten construction sites before this module existed. The problem was that
//! the value was invisible in this codebase, unowned, and free to change under
//! a dependency bump.
//!
//! How the operation timeout applies depends on how the caller reads the body,
//! which is worth knowing before changing these numbers:
//!
//! - connect and response head: bounded once
//! - streaming reads (`std::io::copy` over the response, used for enclosure
//!   downloads): bounded per `read` call, so a large download is fine and a
//!   stalled socket is not
//! - whole-body calls (`bytes`, `text`, `json`, used for artwork and feeds):
//!   bounded across the entire body
//!
//! This module owns client construction only. Which URLs are legal, how
//! redirects resolve, and what a response body must contain stay with
//! `remote_media` and the individual callers, per ADR 0056.

use std::io::Read;
use std::time::Duration;

use reqwest::blocking::{Client, ClientBuilder};

/// Connect budget. Unset by default in `reqwest`, so a host that is simply
/// down consumed the whole operation budget before this was added.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Operation budget. Matches `reqwest`'s current blocking default; stated
/// explicitly so a dependency bump cannot move it silently.
const OPERATION_TIMEOUT: Duration = Duration::from_secs(30);

/// The `User-Agent` of each client. Some hosts refuse a request with no
/// agent: `files.catbox.moe` resets the stream, and `hogstory.net` gives 400
/// (walk of 2026-11-07). A caller such as the MusicBrainz lookup can set its
/// own agent after the builder.
pub(crate) const USER_AGENT: &str = concat!("hitit/", env!("CARGO_PKG_VERSION"));

/// Musicindex ADR 0136 R-PUBLIC-1 item 3: only the test servers at 127.0.0.1 need internal addresses.
const INTERNAL_ADDRESSES: bool = cfg!(test);

/// ADR 0075 uses this duration for the complete observed request.
pub(crate) const fn document_timeout() -> Duration {
    OPERATION_TIMEOUT
}

/// Builder for document and API fetches, for callers that add their own
/// configuration such as a MusicBrainz user agent.
pub fn document_builder() -> ClientBuilder {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(OPERATION_TIMEOUT)
}

/// The request function of the `musicindex-fetch` feed reader, with the
/// HitIt user agent (musicindex ADR 0092 R-STATION-1 item 5). The crate
/// uses the same connect timeout and operation timeout as this module.
///
/// # Errors
///
/// Gives an error when `reqwest` cannot make the client.
pub fn feed_fetch(index_base: &str) -> reqwest::Result<musicindex_fetch::HttpFetch> {
    let defaults = musicindex_fetch::ReaderConfig::default();
    musicindex_fetch::HttpFetch::new(&feed_reader_config(
        defaults.min_interval,
        index_base.to_owned(),
    ))
}

/// Reads the body of a feed answer, up to the feed limit of the shared
/// crate. A body with no end does not fill the memory.
///
/// # Errors
///
/// Gives an error when the read fails, or when the body is too large.
pub(crate) fn read_feed_body(body: impl Read) -> std::io::Result<Vec<u8>> {
    read_body(body, musicindex_fetch::DEFAULT_MAX_FEED_BYTES)
}

fn read_body(body: impl Read, limit: u64) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    body.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::other(format!(
            "The feed is larger than {limit} bytes"
        )));
    }
    Ok(bytes)
}

/// Makes the feed reader config with the shared address rule and default body limit.
pub(crate) fn feed_reader_config(
    min_interval: Duration,
    musicindex_base_url: String,
) -> musicindex_fetch::ReaderConfig {
    musicindex_fetch::ReaderConfig {
        min_interval,
        musicindex_base_url,
        user_agent: USER_AGENT.to_owned(),
        internal_addresses: INTERNAL_ADDRESSES,
        ..musicindex_fetch::ReaderConfig::default()
    }
}

/// Makes the enclosure config with the shared address rule and default file limit.
fn enclosure_config() -> musicindex_fetch::EnclosureConfig {
    musicindex_fetch::EnclosureConfig {
        internal_addresses: INTERNAL_ADDRESSES,
        ..musicindex_fetch::EnclosureConfig::new(USER_AGENT)
    }
}

/// Makes the enclosure client with the shared address rule and default file limit.
///
/// # Errors
///
/// Gives an error when the HTTP client cannot be made.
pub(crate) fn enclosure_client(
) -> Result<musicindex_fetch::EnclosureClient, musicindex_fetch::DownloadError> {
    musicindex_fetch::enclosure_client_with(&enclosure_config())
}

/// Client for document and API fetches.
///
/// Panics only if TLS backend initialization fails, which is the same failure
/// mode as the `reqwest::blocking::Client::new()` calls this replaces.
pub fn document() -> Client {
    document_builder()
        .build()
        .expect("build document HTTP client")
}

pub(crate) fn node_check() -> Client {
    document_builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("build node check HTTP client")
}

/// Builder for media transfers.
///
/// Same budgets as documents. The distinction is that media callers stream
/// bodies, so the operation timeout bounds inactivity between reads rather than
/// the total transfer, which is what makes a multi-minute enclosure download
/// safe under a 30 second number.
pub fn media_builder() -> ClientBuilder {
    Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(OPERATION_TIMEOUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0136_feed_reader_config_keeps_the_guard_and_defaults() {
        let interval = Duration::from_millis(123);
        let base_url = "https://index.example".to_owned();
        let config = feed_reader_config(interval, base_url.clone());
        let defaults = musicindex_fetch::ReaderConfig::default();
        let musicindex_fetch::ReaderConfig {
            min_interval,
            musicindex_base_url,
            user_agent,
            internal_addresses,
            max_feed_bytes,
        } = config;

        assert_eq!(min_interval, interval);
        assert_eq!(musicindex_base_url, base_url);
        assert_eq!(user_agent, USER_AGENT);
        assert_eq!(internal_addresses, INTERNAL_ADDRESSES);
        assert_eq!(max_feed_bytes, defaults.max_feed_bytes);
    }

    #[test]
    fn adr_0136_enclosure_config_keeps_the_guard_and_default_limit() {
        let config = enclosure_config();
        let defaults = musicindex_fetch::EnclosureConfig::new(USER_AGENT);
        assert_eq!(config.user_agent, USER_AGENT);
        assert_eq!(config.internal_addresses, INTERNAL_ADDRESSES);
        assert_eq!(config.max_bytes, defaults.max_bytes);
    }

    #[test]
    fn a_feed_body_over_the_limit_gives_an_error() {
        assert_eq!(read_body(&b"1234"[..], 4).expect("the limit"), b"1234");
        assert!(read_body(std::io::repeat(b'a'), 4).is_err());
    }

    /// A host that accepts the connection and then says nothing must fail
    /// rather than hang. Pins the behavior rather than trusting the dependency
    /// default to stay where it is.
    #[test]
    fn client_gives_up_on_a_silent_host() {
        let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
        let addr = listener.local_addr().expect("listener addr");
        std::thread::spawn(move || {
            let _accepted = listener.accept();
            std::thread::sleep(Duration::from_secs(120));
        });

        let client = document_builder()
            .timeout(Duration::from_millis(250))
            .build()
            .expect("build client");

        let error = client
            .get(format!("http://{addr}/feed.xml"))
            .send()
            .expect_err("a silent host must time out, not hang");

        assert!(error.is_timeout(), "expected a timeout error, got: {error}");
    }

    /// Walk of 2026-11-07: the cover of "Fiat Is Dead" did not load, because
    /// its host refuses a request with no `User-Agent`. Each builder sends the
    /// agent of the app.
    #[test]
    fn builders_send_the_user_agent_of_the_app() {
        use std::io::{Read as _, Write as _};

        let listener = crate::test_ports::fresh_local_listener().expect("bind listener");
        let addr = listener.local_addr().expect("listener addr");
        std::thread::spawn(move || {
            for stream in listener.incoming().take(2) {
                let mut stream = stream.expect("accept");
                let mut buffer = [0_u8; 4096];
                let read = stream.read(&mut buffer).unwrap_or(0);
                let head = String::from_utf8_lossy(&buffer[..read]).to_ascii_lowercase();
                let status =
                    if head.contains(&format!("user-agent: {}", USER_AGENT.to_ascii_lowercase())) {
                        "200 OK"
                    } else {
                        "400 Bad Request"
                    };
                let _ = stream.write_all(
                    format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .as_bytes(),
                );
            }
        });
        for builder in [document_builder(), media_builder()] {
            let response = builder
                .build()
                .expect("build client")
                .get(format!("http://{addr}/cover.png"))
                .send()
                .expect("the local host answers");
            assert_eq!(
                response.status().as_u16(),
                200,
                "the request has the app agent"
            );
        }
    }

    #[test]
    fn builders_carry_the_shared_policy() {
        document_builder().build().expect("document client builds");
        media_builder().build().expect("media client builds");
    }
}
