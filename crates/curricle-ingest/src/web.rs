//! Fetch one page the person asked for, without letting the address reach anything local.
//!
//! Each hop resolves its host once, refuses the hop unless every address is public, and connects to
//! exactly those addresses, so a second DNS answer cannot redirect the connection.

mod address;

use std::io::Read;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use ureq::config::Config;
use ureq::http::Uri;
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::{Agent, http};
use url::Url;

use crate::{Error, Limits};

const MAX_REDIRECTS: usize = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// For the whole fetch, redirects included.
const TOTAL_TIMEOUT: Duration = Duration::from_secs(20);
/// `ureq` keeps at most this many addresses.
const MAX_ADDRESSES: usize = 16;
const CONTENT_TYPES: &[&str] = &[
    "text/html",
    "application/xhtml+xml",
    "text/plain",
    "text/markdown",
    "application/pdf",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/json",
    "application/ld+json",
];

/// A downloaded resource; `url` is the address after redirects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    pub url: String,
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
}

type Lookup = Arc<dyn Fn(&str, u16) -> std::io::Result<Vec<IpAddr>> + Send + Sync>;

/// Download a page or a document from the public internet.
pub fn fetch(url: &str, limits: &Limits) -> Result<Fetched, Error> {
    Client::new(Arc::new(system_lookup)).fetch(url, limits)
}

fn system_lookup(host: &str, port: u16) -> std::io::Result<Vec<IpAddr>> {
    Ok((host, port).to_socket_addrs()?.map(|a| a.ip()).collect())
}

struct Client {
    lookup: Lookup,
    /// For the whole fetch.
    timeout: Duration,
    /// Tests serve from a local port; no other build can reach loopback.
    #[cfg(test)]
    local_port: Option<u16>,
}

/// Hands `ureq` the addresses that were already checked.
#[derive(Debug)]
struct Pinned(Vec<SocketAddr>);

impl Resolver for Pinned {
    fn resolve(&self, _: &Uri, _: &Config, _: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut out = self.empty();
        for address in self.0.iter().take(MAX_ADDRESSES) {
            out.push(*address);
        }
        Ok(out)
    }
}

enum Hop {
    Redirect(Url),
    Done(Fetched),
}

impl Client {
    fn new(lookup: Lookup) -> Self {
        Self {
            lookup,
            timeout: TOTAL_TIMEOUT,
            #[cfg(test)]
            local_port: None,
        }
    }

    fn fetch(&self, url: &str, limits: &Limits) -> Result<Fetched, Error> {
        let started = Instant::now();
        let mut url = parse(url)?;
        for _ in 0..=MAX_REDIRECTS {
            let left = self.timeout.checked_sub(started.elapsed()).filter(|d| !d.is_zero());
            let left = left.ok_or_else(|| Error::Network("timed out".into()))?;
            match self.hop(url, left, limits)? {
                Hop::Redirect(next) => url = next,
                Hop::Done(fetched) => return Ok(fetched),
            }
        }
        Err(Error::LimitExceeded("redirects"))
    }

    fn allowed_port(&self, port: u16) -> bool {
        #[cfg(test)]
        if self.local_port == Some(port) {
            return true;
        }
        matches!(port, 80 | 443)
    }

    fn allowed_address(&self, address: IpAddr, port: u16) -> bool {
        #[cfg(test)]
        if self.local_port == Some(port) && address == IpAddr::from([127, 0, 0, 1]) {
            return true;
        }
        let _ = port;
        address::is_public(address)
    }

    /// Check the address of a URL and return the only places the connection may go.
    fn pin(&self, url: &Url, timeout: Duration) -> Result<Vec<SocketAddr>, Error> {
        let port = url.port_or_known_default().ok_or(Error::InvalidUrl("no port"))?;
        if !self.allowed_port(port) {
            return Err(Error::BlockedAddress(format!("port {port}")));
        }
        let addresses = match url.host() {
            Some(url::Host::Ipv4(ip)) => vec![IpAddr::V4(ip)],
            Some(url::Host::Ipv6(ip)) => vec![IpAddr::V6(ip)],
            Some(url::Host::Domain(host)) => resolve(&self.lookup, host, port, timeout)?,
            None => return Err(Error::InvalidUrl("no host")),
        };
        if addresses.is_empty() {
            return Err(Error::Network("the host has no address".into()));
        }
        if let Some(bad) = addresses.iter().find(|a| !self.allowed_address(**a, port)) {
            return Err(Error::BlockedAddress(bad.to_string()));
        }
        Ok(addresses.into_iter().map(|ip| SocketAddr::new(ip, port)).collect())
    }

    fn hop(&self, url: Url, timeout: Duration, limits: &Limits) -> Result<Hop, Error> {
        let addresses = self.pin(&url, timeout)?;
        // ring keeps the build free of a C toolchain; it has no post-quantum key exchange.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        let config = Agent::config_builder()
            .tls_config(tls)
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(CONNECT_TIMEOUT.min(timeout)))
            .timeout_global(Some(timeout))
            .user_agent(concat!("curricle/", env!("CARGO_PKG_VERSION")))
            .build();
        let agent = Agent::with_parts(config, DefaultConnector::default(), Pinned(addresses));
        let mut response = agent
            .get(url.as_str())
            .header("Accept-Encoding", "identity")
            .call()
            .map_err(|e| Error::Network(e.to_string()))?;
        let status = response.status().as_u16();
        let header = |name: http::HeaderName| response.headers().get(name).and_then(|v| v.to_str().ok());
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            let location = header(http::header::LOCATION).ok_or(Error::HttpStatus(status))?;
            let next = url.join(location).map_err(|_| Error::InvalidUrl("bad redirect"))?;
            return Ok(Hop::Redirect(parse(next.as_str())?));
        }
        if !(200..300).contains(&status) {
            return Err(Error::HttpStatus(status));
        }
        let content_type = header(http::header::CONTENT_TYPE).map(str::to_owned);
        let kind = content_type.as_deref().and_then(|c| c.split(';').next()).unwrap_or_default().trim();
        if !CONTENT_TYPES.iter().any(|t| kind.eq_ignore_ascii_case(t)) {
            return Err(Error::UnsupportedFormat);
        }
        if header(http::header::CONTENT_ENCODING).is_some_and(|e| !e.eq_ignore_ascii_case("identity")) {
            return Err(Error::UnsupportedFormat);
        }
        let mut bytes = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limits.max_bytes as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| Error::Network(e.to_string()))?;
        if bytes.len() > limits.max_bytes {
            return Err(Error::TooLarge(limits.max_bytes));
        }
        Ok(Hop::Done(Fetched { url: url.into(), bytes, content_type }))
    }
}

/// The system resolver cannot be interrupted, so it runs on a thread that may be abandoned.
fn resolve(lookup: &Lookup, host: &str, port: u16, timeout: Duration) -> Result<Vec<IpAddr>, Error> {
    let (send, receive) = mpsc::channel();
    let (lookup, host) = (Arc::clone(lookup), host.to_owned());
    std::thread::spawn(move || send.send(lookup(&host, port)));
    receive
        .recv_timeout(timeout.min(CONNECT_TIMEOUT))
        .map_err(|_| Error::Network("name resolution timed out".into()))?
        .map_err(|e| Error::Network(e.to_string()))
}

/// Accept only plain web URLs. An IP address must be written the usual way: forms such as
/// `0x7f.1` or `2130706433` exist to slip past filters.
fn parse(input: &str) -> Result<Url, Error> {
    let url = Url::parse(input).map_err(|_| Error::InvalidUrl("cannot be parsed"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(Error::InvalidUrl("only http and https"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Error::InvalidUrl("user information is not allowed"));
    }
    if matches!(url.host(), Some(url::Host::Ipv4(_) | url::Host::Ipv6(_))) {
        let canonical = url.host_str().unwrap_or_default();
        let written =
            input.split_once("://").map(|(_, rest)| rest.split(['/', '?', '#']).next().unwrap_or_default());
        let plain = written.and_then(|w| w.strip_prefix(canonical));
        if !plain.is_some_and(|p| p.is_empty() || p.starts_with(':')) {
            return Err(Error::BlockedAddress("an IP address in an unusual form".into()));
        }
    }
    Ok(url)
}

#[cfg(test)]
mod tests;
