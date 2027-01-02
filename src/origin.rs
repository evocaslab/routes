//! The public address of an app: what links made with no request start with, and which request origins are its own.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::Base;

/// Hosts that are this machine, where plain `http` is always fine.
const LOCAL_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

/// Whether plain `http` is accepted away from this machine.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Http {
    /// Only for `localhost`, `127.0.0.1` and `[::1]`.
    #[default]
    LocalOnly,
    /// For any host: an app on a LAN or a private network, without TLS.
    Any,
}

/// Why a text is not a usable address. It never holds the text, which may carry a password.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum OriginError {
    /// Not `http(s)://host[:port][/base]`: another scheme, credentials, a query, a fragment, a bad host or port.
    Malformed,
    /// Plain `http` away from this machine, under [`Http::LocalOnly`].
    InsecureHttp,
    /// The host name is not ASCII: write it in its `xn--` form, as a browser sends it.
    NonAsciiHost,
}

impl fmt::Display for OriginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "not an address: want `http(s)://host[:port][/path]`",
            Self::InsecureHttp => "plain `http` is accepted for this machine only: use `https`",
            Self::NonAsciiHost => "the host name is not ASCII: write it in its `xn--` form",
        })
    }
}

impl std::error::Error for OriginError {}

/// Scheme, host and port as a browser writes an origin: lower case, no path, no default port.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Origin {
    text: String,
    host: String,
}

impl Origin {
    /// Parse `http(s)://host[:port]`, with at most a `/` after it.
    ///
    /// The host is an ASCII name (an international one in its `xn--` form), an IPv4 address or a bracketed IPv6
    /// address.
    ///
    /// ```
    /// use routes::{Http, Origin};
    ///
    /// let origin = Origin::parse("HTTPS://App.Example.org:443/", Http::LocalOnly)?;
    /// assert_eq!(origin.as_str(), "https://app.example.org");
    /// # Ok::<(), routes::OriginError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`OriginError`] for anything else.
    pub fn parse(text: &str, http: Http) -> Result<Self, OriginError> {
        let (origin, path) = split(text, http)?;
        if matches!(path, "" | "/") {
            Ok(origin)
        } else {
            Err(OriginError::Malformed)
        }
    }

    /// The origin a request was made to, or `None` when it names no usable one.
    ///
    /// `X-Forwarded-Host` and `X-Forwarded-Proto` are read only when `peer` (the address of the connection) is one
    /// of `trusted_proxies`, and then the last entry, the one the nearest proxy wrote. Every other caller names its
    /// origin with `Host` only. Without a forwarded scheme it is `http` for this machine's names, else `https`.
    ///
    /// `values` gives the lines of a header by its lower-case name; for `axum` or `http`:
    /// `|name| headers.get_all(name).iter().map(HeaderValue::as_bytes)`. An HTTP/2 request has no `Host` header:
    /// give the authority of its URI for `host`.
    ///
    /// The answer is what the caller says, not a proof: never store it or build a link on it as it is. Pick among
    /// configured addresses with [`OriginSet::for_request`].
    pub fn of_request<'a, I>(
        peer: IpAddr,
        trusted_proxies: &[IpAddr],
        values: impl Fn(&'static str) -> I,
        http: Http,
    ) -> Option<Self>
    where
        I: IntoIterator<Item = &'a [u8]>,
    {
        // An unreadable line stays the last one (as an empty text), so it cannot hand over to an earlier line.
        let last = |name| {
            let line = values(name).into_iter().last()?;
            Some(std::str::from_utf8(line).unwrap_or_default().trim())
        };
        // A dual-stack listener sees an IPv4 proxy as `::ffff:a.b.c.d`.
        let proxied = trusted_proxies
            .iter()
            .any(|proxy| proxy.to_canonical() == peer.to_canonical());
        // Forwarded headers are lists a proxy appends to; `Host` is one value, so a comma there stays and is refused.
        let forwarded = |name| {
            let line = if proxied { last(name) } else { None };
            line.map(|line| line.rsplit(',').next().unwrap_or_default().trim())
        };
        let host = forwarded("x-forwarded-host").or_else(|| last("host"))?;
        // A slash would read as a path.
        if host.contains('/') {
            return None;
        }
        let scheme = match forwarded("x-forwarded-proto") {
            Some(scheme) => scheme,
            None if Self::parse(&format!("http://{host}"), Http::LocalOnly).is_ok() => "http",
            None => "https",
        };
        Self::parse(&format!("{scheme}://{host}"), http).ok()
    }

    /// The origin as text, with no trailing slash.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The host alone, an IPv6 address in its brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Whether the host is `domain` or a name under it (where a passkey bound to `domain` can be used).
    #[must_use]
    pub fn is_within(&self, domain: &str) -> bool {
        self.host
            .strip_suffix(&domain.to_ascii_lowercase())
            .is_some_and(|under| under.is_empty() || under.ends_with('.'))
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// An address people open an app at: an [`Origin`] and the base path it is mounted under, with no trailing slash.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct PublicUrl {
    text: String,
    origin: Origin,
}

impl PublicUrl {
    /// Parse `http(s)://host[:port][/base]`, the host as in [`Origin::parse`].
    ///
    /// The base path may not hold a `%` escape, an empty segment or a `.` or `..` segment.
    ///
    /// ```
    /// use routes::{Http, Method, PublicUrl, Route, Table};
    /// const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
    ///
    /// let url = PublicUrl::parse("https://example.org/app/", Http::LocalOnly)?;
    /// let link = routes::href!(ROUTES, &url.base(), "item", id = 7);
    /// assert_eq!(link.as_deref(), Ok("https://example.org/app/items/7"));
    /// # Ok::<(), routes::OriginError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`OriginError`] for anything else.
    pub fn parse(text: &str, http: Http) -> Result<Self, OriginError> {
        let (origin, path) = split(text, http)?;
        let path = path.trim_end_matches('/');
        if path.contains("//") || path.split('/').any(|segment| matches!(segment, "." | "..")) {
            return Err(OriginError::Malformed);
        }
        Ok(Self {
            text: format!("{origin}{path}"),
            origin,
        })
    }

    /// The address as text, with no trailing slash.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Its origin.
    #[must_use]
    pub const fn origin(&self) -> &Origin {
        &self.origin
    }

    /// The [`Base`] for [`Table::href`](crate::Table::href).
    #[must_use]
    pub fn base(&self) -> Base {
        let origin = self.origin.as_str();
        Base {
            origin: origin.to_owned(),
            prefix: self
                .text
                .strip_prefix(origin)
                .unwrap_or_default()
                .to_owned(),
        }
    }

    /// The absolute link to a path from the app root that was built elsewhere (a page path, a token link).
    ///
    /// # Errors
    ///
    /// [`OriginError::Malformed`] when `path` does not start with a single `/`.
    pub fn link(&self, path: &str) -> Result<String, OriginError> {
        if path.starts_with('/') && !path.starts_with("//") {
            Ok(format!("{}{path}", self.text))
        } else {
            Err(OriginError::Malformed)
        }
    }
}

impl fmt::Display for PublicUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// How a scope's configured addresses and its DNS or tunnel entries differ ([`OriginSet::drift`]).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct OriginDrift {
    /// Configured public addresses whose host has no DNS or tunnel entry.
    pub missing: Vec<PublicUrl>,
    /// DNS or tunnel entries that no configured public address uses.
    pub unused: Vec<String>,
}

impl OriginDrift {
    /// Whether the configured addresses and the entries agree.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.missing.is_empty() && self.unused.is_empty()
    }
}

/// The addresses of one scope (the whole app, or one tenant): the main one and its aliases.
///
/// The app stores them; build the set from what it loaded. A link made with no request uses [`OriginSet::main`]; an
/// answer to a request uses [`OriginSet::for_request`], which never leaves the set.
///
/// ```
/// use routes::{Http, Origin, OriginSet, PublicUrl};
///
/// let url = |text| PublicUrl::parse(text, Http::LocalOnly);
/// let set = OriginSet::new(Some(url("https://main.example.org")?), [url("https://alias.example.org")?]);
///
/// let asked = Origin::parse("https://alias.example.org", Http::LocalOnly)?;
/// assert_eq!(set.for_request(Some(&asked)).map(PublicUrl::as_str), Some("https://alias.example.org"));
/// let spoofed = Origin::parse("https://evil.test", Http::LocalOnly)?;
/// assert_eq!(set.for_request(Some(&spoofed)), set.main());
/// assert!(!set.is_allowed("https://evil.test"));
/// # Ok::<(), routes::OriginError>(())
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OriginSet {
    main: Option<PublicUrl>,
    aliases: Vec<PublicUrl>,
}

impl OriginSet {
    /// A set of a main address, if one is chosen, and the other ones.
    #[must_use]
    pub fn new(main: Option<PublicUrl>, aliases: impl IntoIterator<Item = PublicUrl>) -> Self {
        Self {
            main,
            aliases: aliases.into_iter().collect(),
        }
    }

    /// Add a wider scope's address (the deployment's own setting): the main one when none is chosen, else an alias.
    #[must_use]
    pub fn with_fallback(mut self, url: Option<PublicUrl>) -> Self {
        if self.main.is_none() {
            self.main = url;
        } else {
            self.aliases.extend(url);
        }
        self
    }

    /// The address for links made with no request.
    #[must_use]
    pub const fn main(&self) -> Option<&PublicUrl> {
        self.main.as_ref()
    }

    /// Every configured address, the main one first.
    pub fn urls(&self) -> impl Iterator<Item = &PublicUrl> {
        self.main.iter().chain(&self.aliases)
    }

    /// `path` on every address, the main one first, each link once: what an OAuth provider takes as redirect URIs.
    /// The same path on [`OriginSet::main`] is the link for a mail, so the two come from one list.
    ///
    /// # Errors
    ///
    /// Those of [`PublicUrl::link`].
    ///
    /// ```
    /// use routes::{Http, OriginSet, PublicUrl};
    ///
    /// let url = |text| PublicUrl::parse(text, Http::LocalOnly);
    /// let set = OriginSet::new(Some(url("https://example.org")?), [url("https://alias.example.org/app")?]);
    /// assert_eq!(
    ///     set.links("/auth/callback")?,
    ///     ["https://example.org/auth/callback", "https://alias.example.org/app/auth/callback"]
    /// );
    /// # Ok::<(), routes::OriginError>(())
    /// ```
    pub fn links(&self, path: &str) -> Result<Vec<String>, OriginError> {
        let mut links = Vec::new();
        for url in self.urls() {
            let link = url.link(path)?;
            if !links.contains(&link) {
                links.push(link);
            }
        }
        Ok(links)
    }

    /// The configured address at this origin, the main one first.
    #[must_use]
    pub fn find(&self, origin: &Origin) -> Option<&PublicUrl> {
        self.urls().find(|url| url.origin() == origin)
    }

    /// The address for an answer to a request: the configured one at the origin it named, else the main one.
    #[must_use]
    pub fn for_request(&self, asked: Option<&Origin>) -> Option<&PublicUrl> {
        asked
            .and_then(|origin| self.find(origin))
            .or_else(|| self.main())
    }

    /// Whether an `Origin` header names one of the addresses. `null` and anything malformed does not.
    #[must_use]
    pub fn is_allowed(&self, origin: &str) -> bool {
        // The set already holds only what its scheme rule accepted.
        Origin::parse(origin, Http::Any).is_ok_and(|origin| self.find(&origin).is_some())
    }

    /// Compare the configured addresses with the hosts of DNS records or a tunnel's ingress rules.
    ///
    /// Entries are matched as ASCII hostnames, ignoring case and any trailing `.`. Blank entries (such as a
    /// tunnel's catch-all rule with no hostname) are ignored. Each configured address whose [`Origin::host`] has
    /// no matching entry is reported in [`OriginDrift::missing`]; each distinct entry that no configured address
    /// uses is reported in [`OriginDrift::unused`].
    ///
    /// ```
    /// use routes::{Http, OriginSet, PublicUrl};
    ///
    /// let url = |text| PublicUrl::parse(text, Http::LocalOnly);
    /// let set = OriginSet::new(
    ///     Some(url("https://app.example.org")?),
    ///     [url("https://missing.example.org/app")?],
    /// );
    /// let drift = set.drift(["APP.EXAMPLE.ORG.", "old.example.org"]);
    /// assert_eq!(drift.missing, [url("https://missing.example.org/app")?]);
    /// assert_eq!(drift.unused, ["old.example.org"]);
    /// # Ok::<(), routes::OriginError>(())
    /// ```
    #[must_use]
    pub fn drift<I>(&self, entries: I) -> OriginDrift
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let mut normalized: Vec<String> = Vec::new();
        for entry in entries {
            let host = entry
                .as_ref()
                .trim()
                .trim_end_matches('.')
                .to_ascii_lowercase();
            if !host.is_empty() && !normalized.contains(&host) {
                normalized.push(host);
            }
        }
        let mut missing = Vec::new();
        for url in self.urls() {
            if !normalized.iter().any(|host| host == url.origin().host()) && !missing.contains(url)
            {
                missing.push(url.clone());
            }
        }
        let unused = normalized
            .into_iter()
            .filter(|host| !self.urls().any(|url| url.origin().host() == host))
            .collect();
        OriginDrift { missing, unused }
    }
}

/// The origin of an address and the path after it, as written.
fn split(text: &str, http: Http) -> Result<(Origin, &str), OriginError> {
    let (scheme, rest) = text.split_once("://").ok_or(OriginError::Malformed)?;
    let scheme = scheme.to_ascii_lowercase();
    let default_port = match scheme.as_str() {
        "https" => 443,
        "http" => 80,
        _ => return Err(OriginError::Malformed),
    };
    let unsafe_char =
        |c: char| c.is_whitespace() || c.is_control() || matches!(c, '@' | '?' | '#' | '\\' | '%');
    if rest.contains(unsafe_char) {
        return Err(OriginError::Malformed);
    }
    let (authority, path) = rest.find('/').map_or((rest, ""), |at| rest.split_at(at));
    let (host, port) = host_and_port(authority)?;
    if scheme == "http" && http == Http::LocalOnly && !LOCAL_HOSTS.contains(&host.as_str()) {
        return Err(OriginError::InsecureHttp);
    }
    let text = match port {
        Some(port) if port != default_port => format!("{scheme}://{host}:{port}"),
        _ => format!("{scheme}://{host}"),
    };
    Ok((Origin { text, host }, path))
}

/// `host[:port]`, the host in lower case and an IPv6 address in its shortest form.
fn host_and_port(authority: &str) -> Result<(String, Option<u16>), OriginError> {
    let bad = OriginError::Malformed;
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (address, after) = bracketed.split_once(']').unwrap_or((bracketed, ""));
        let address: Ipv6Addr = address.parse().map_err(|_| bad)?;
        let port = if after.is_empty() {
            None
        } else {
            Some(after.strip_prefix(':').ok_or(bad)?)
        };
        (format!("[{address}]"), port)
    } else {
        let (host, port) = authority
            .split_once(':')
            .map_or((authority, None), |(host, port)| (host, Some(port)));
        if !host.is_ascii() {
            return Err(OriginError::NonAsciiHost);
        }
        let bad_label = |label: &str| {
            label.is_empty()
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        if host.split('.').any(bad_label) {
            return Err(bad);
        }
        // A browser reads a host that ends in a number as IPv4 (`127.1` is `127.0.0.1`): take the dotted form only.
        let last_label = host.rsplit('.').next().unwrap_or_default();
        let numeric = last_label.bytes().all(|b| b.is_ascii_digit())
            || last_label.starts_with("0x")
            || last_label.starts_with("0X");
        if numeric && host.parse::<Ipv4Addr>().is_err() {
            return Err(bad);
        }
        (host.to_ascii_lowercase(), port)
    };
    let port = port
        .map(|digits| {
            // `u16::from_str` would take a `+`.
            digits
                .bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| digits.parse().ok())
                .flatten()
                .filter(|port| *port != 0)
                .ok_or(bad)
        })
        .transpose()?;
    Ok((host, port))
}
