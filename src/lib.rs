//! `routes`: named routes for web apps, so an app keeps its URLs in ONE registry and builds links from it.
//!
//! A [`Route`] has a name, an HTTP [`Method`] and a path template with `{param}` placeholders (and `{*rest}`
//! for a tail that may hold `/`). A [`Table`] is the registry: [`Table::path`] builds a path from a name and
//! parameters, percent-encoding each value. A [`Base`] holds the mount prefix and the optional public origin, so an
//! app served under `/app/` or behind a tunnel builds right links: [`Table::href`] joins both.
//!
//! A built path never holds a `.` or `..` segment, which a client or proxy would resolve to another route:
//! such a value is a [`RouteError::DotSegment`].
//!
//! Nothing here panics: a wrong name or parameter set is a [`RouteError`].
//!
//! ```
//! use routes::{Base, Method, Route, Table};
//!
//! const ROUTES: Table = Table::new(&[
//!     Route::new("item", Method::Get, "/api/v1/items/{id}"),
//!     Route::new("files", Method::Get, "/files/{*path}"),
//! ]);
//!
//! assert_eq!(ROUTES.path("item", &[("id", "a b")])?, "/api/v1/items/a%20b");
//!
//! let base = Base::parse("https://example.com/app/")?;
//! assert_eq!(
//!     ROUTES.href(&base, "files", &[("path", "docs/a b.txt")])?,
//!     "https://example.com/app/files/docs/a%20b.txt"
//! );
//! # Ok::<(), routes::RouteError>(())
//! ```
#![deny(missing_docs)]

use std::fmt::{self, Write as _};

/// The HTTP method of a [`Route`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[non_exhaustive]
pub enum Method {
    /// `GET`
    Get,
    /// `POST`
    Post,
    /// `PUT`
    Put,
    /// `PATCH`
    Patch,
    /// `DELETE`
    Delete,
    /// `HEAD`
    Head,
    /// `OPTIONS`
    Options,
}

impl Method {
    /// The method as the upper-case token of the HTTP request line.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }
}

/// Why a path or link could not be built.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum RouteError {
    /// No route has this name.
    UnknownRoute(String),
    /// The template has a placeholder the caller gave no value for.
    MissingParam(String),
    /// The caller gave a value the template has no placeholder for (a typo would otherwise vanish).
    UnusedParam(String),
    /// The template has an unclosed or empty `{}` placeholder.
    BadTemplate(String),
    /// The base is not an absolute path (`/x`) or an `http(s)://host[/x]` URL.
    BadBase(String),
    /// The built path of this template would hold a `.` or `..` segment.
    DotSegment(String),
}

impl fmt::Display for RouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRoute(name) => write!(f, "no route named `{name}`"),
            Self::MissingParam(name) => write!(f, "missing value for path parameter `{name}`"),
            Self::UnusedParam(name) => write!(f, "the route has no path parameter `{name}`"),
            Self::BadTemplate(path) => write!(f, "bad path template `{path}`"),
            Self::BadBase(base) => write!(
                f,
                "bad base `{base}`: want `/prefix` or `http(s)://host/prefix`"
            ),
            Self::DotSegment(path) => {
                write!(f, "path `{path}` would get a `.` or `..` segment")
            }
        }
    }
}

impl std::error::Error for RouteError {}

/// One named route: a method and a path template from the app root.
///
/// Build it with [`Route::new`]: the struct is `#[non_exhaustive]`, so a later version can add a field without
/// breaking a consumer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Route {
    /// The unique name code uses to ask for this route.
    pub name: &'static str,
    /// The HTTP method.
    pub method: Method,
    /// The path template, e.g. `/api/v1/items/{id}`; `{*rest}` takes a tail that may hold `/`.
    pub path: &'static str,
}

impl Route {
    /// A route; `const`, so a [`Table`] can be a `const` or `static`.
    #[must_use]
    pub const fn new(name: &'static str, method: Method, path: &'static str) -> Self {
        Self { name, method, path }
    }

    /// Build the path, percent-encoding each value.
    ///
    /// # Errors
    ///
    /// [`RouteError::MissingParam`] when a placeholder has no value, [`RouteError::UnusedParam`] when a value has
    /// no placeholder, [`RouteError::BadTemplate`] when the template is malformed, [`RouteError::DotSegment`]
    /// when the path would hold a `.` or `..` segment.
    pub fn build(&self, params: &[(&str, &str)]) -> Result<String, RouteError> {
        let bad = || RouteError::BadTemplate(self.path.to_owned());
        let mut out = String::with_capacity(self.path.len());
        let mut used = vec![false; params.len()];
        let mut rest = self.path;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let close = after.find('}').ok_or_else(bad)?;
            let token = &after[..close];
            let (name, keep_slash) = token
                .strip_prefix('*')
                .map_or((token, false), |n| (n, true));
            if name.is_empty() {
                return Err(bad());
            }
            let index = params.iter().position(|(key, _)| *key == name);
            let (_, value) = index
                .and_then(|i| params.get(i))
                .ok_or_else(|| RouteError::MissingParam(name.to_owned()))?;
            if let Some(i) = index.and_then(|i| used.get_mut(i)) {
                *i = true;
            }
            encode_into(&mut out, value, keep_slash);
            rest = &after[close + 1..];
        }
        out.push_str(rest);
        if let Some(((name, _), _)) = params.iter().zip(&used).find(|(_, was_used)| !**was_used) {
            return Err(RouteError::UnusedParam((*name).to_owned()));
        }
        // Checked on the result, so a segment put together from a value and the template text counts too.
        if out.split('/').any(|segment| matches!(segment, "." | "..")) {
            return Err(RouteError::DotSegment(self.path.to_owned()));
        }
        Ok(out)
    }
}

/// The registry: every route of an app, looked up by name.
#[derive(Clone, Copy, Debug)]
pub struct Table {
    routes: &'static [Route],
}

impl Table {
    /// A table over a static slice of routes.
    #[must_use]
    pub const fn new(routes: &'static [Route]) -> Self {
        Self { routes }
    }

    /// Every route, in declaration order (for registering them with a router, or an `OpenAPI` test).
    #[must_use]
    pub const fn routes(&self) -> &'static [Route] {
        self.routes
    }

    /// The route with this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&'static Route> {
        self.routes.iter().find(|route| route.name == name)
    }

    /// The path of a named route, from the app root (no prefix, no origin).
    ///
    /// # Errors
    ///
    /// [`RouteError::UnknownRoute`] for an unknown name, plus the errors of [`Route::build`].
    pub fn path(&self, name: &str, params: &[(&str, &str)]) -> Result<String, RouteError> {
        self.get(name)
            .ok_or_else(|| RouteError::UnknownRoute(name.to_owned()))?
            .build(params)
    }

    /// The link of a named route: the [`Base`] origin and prefix, then the path.
    ///
    /// # Errors
    ///
    /// The errors of [`Table::path`].
    pub fn href(
        &self,
        base: &Base,
        name: &str,
        params: &[(&str, &str)],
    ) -> Result<String, RouteError> {
        Ok(base.join(&self.path(name, params)?))
    }

    /// Names that appear more than once (a registry bug; a test asserts this is empty).
    #[must_use]
    pub fn duplicate_names(&self) -> Vec<&'static str> {
        let mut seen: Vec<&'static str> = Vec::new();
        let mut dup: Vec<&'static str> = Vec::new();
        for route in self.routes {
            if seen.contains(&route.name) {
                if !dup.contains(&route.name) {
                    dup.push(route.name);
                }
            } else {
                seen.push(route.name);
            }
        }
        dup
    }
}

/// Where the app is mounted: an optional public origin and a path prefix, applied in one place.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Base {
    origin: String,
    prefix: String,
}

impl Base {
    /// No origin, no prefix: [`Base::join`] returns the path unchanged.
    #[must_use]
    pub const fn root() -> Self {
        Self {
            origin: String::new(),
            prefix: String::new(),
        }
    }

    /// Parse `/prefix`, `/`, `https://host`, or `https://host/prefix`; a trailing `/` is dropped, a query or
    /// fragment is refused.
    ///
    /// # Errors
    ///
    /// [`RouteError::BadBase`] for anything else.
    pub fn parse(text: &str) -> Result<Self, RouteError> {
        let bad = || RouteError::BadBase(text.to_owned());
        let (origin, prefix) = if text.starts_with('/') {
            ("", text)
        } else {
            let after = text
                .strip_prefix("https://")
                .or_else(|| text.strip_prefix("http://"))
                .ok_or_else(bad)?;
            let scheme_len = text.len() - after.len();
            let host_len = after.find('/').unwrap_or(after.len());
            if host_len == 0 {
                return Err(bad());
            }
            text.split_at(scheme_len + host_len)
        };
        if prefix.contains(['?', '#', ' '])
            || origin.contains(['?', '#', ' '])
            || prefix.starts_with("//")
        {
            return Err(bad());
        }
        Ok(Self {
            origin: origin.to_owned(),
            prefix: prefix.trim_end_matches('/').to_owned(),
        })
    }

    /// Put the origin and prefix in front of a path that starts with `/`.
    #[must_use]
    pub fn join(&self, path: &str) -> String {
        format!("{}{}{path}", self.origin, self.prefix)
    }
}

/// Percent-encode `value` into `out`: unreserved characters stay, everything else becomes `%XX` per UTF-8 byte;
/// `/` stays when `keep_slash` (a `{*rest}` tail).
fn encode_into(out: &mut String, value: &str, keep_slash: bool) {
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~')
            || (keep_slash && byte == b'/')
        {
            out.push(char::from(byte));
        } else {
            // Writing to a String cannot fail.
            let _ = write!(out, "%{byte:02X}");
        }
    }
}
