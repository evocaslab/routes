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
//! Nothing here panics at run time: a wrong name or parameter set is a [`RouteError`].
//!
//! The reverse direction is [`Table::match_path`]: from a path to the route and its decoded parameters.
//!
//! For the public address itself there are [`PublicUrl`] (a strict origin and base path), [`Origin::of_request`]
//! (forwarded headers from trusted proxies only) and [`OriginSet`] (one main address and its aliases).
//!
//! # Checked at compile time
//!
//! For a `const` [`Table`], [`path!`], [`href!`] and [`template!`] check the route name and the parameter names
//! while the code compiles (also under `cargo check`). The methods stay for tables and names known only at run time.
//!
//! ```
//! use routes::{Method, Route, Table};
//!
//! const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/api/v1/items/{id}")]);
//!
//! assert_eq!(routes::path!(ROUTES, "item", id = 7)?, "/api/v1/items/7");
//! assert_eq!(routes::template!(ROUTES, "item"), "/api/v1/items/{id}");
//! # Ok::<(), routes::RouteError>(())
//! ```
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

mod contract;
mod matching;
mod origin;

pub use contract::{Change, ChangeKind, Drift};
pub use matching::Matched;
pub use origin::{Http, Origin, OriginDrift, OriginError, OriginSet, PublicUrl};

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
    /// The template has an unclosed, stray or empty `{}` brace.
    BadTemplate(String),
    /// The caller gave two values for one parameter.
    DuplicateParam(String),
    /// The base is not an absolute path (`/x`) or an `http(s)://host[/x]` URL.
    BadBase(String),
    /// The built path of this template would hold a `.` or `..` segment.
    DotSegment(String),
    /// A released table ([`Table::snapshot`]) is damaged, or a route cannot be written to one; this is the line.
    BadSnapshot(String),
}

impl fmt::Display for RouteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRoute(name) => write!(f, "no route named `{name}`"),
            Self::MissingParam(name) => write!(f, "missing value for path parameter `{name}`"),
            Self::UnusedParam(name) => write!(f, "the route has no path parameter `{name}`"),
            Self::BadTemplate(path) => write!(f, "bad path template `{path}`"),
            Self::DuplicateParam(name) => {
                write!(f, "path parameter `{name}` is given more than once")
            }
            Self::BadBase(base) => write!(
                f,
                "bad base `{base}`: want `/prefix` or `http(s)://host/prefix`"
            ),
            Self::DotSegment(path) => {
                write!(f, "path `{path}` would get a `.` or `..` segment")
            }
            Self::BadSnapshot(line) => {
                write!(
                    f,
                    "bad released-table line `{line}`: want a counted header, then `name METHOD path access`"
                )
            }
        }
    }
}

impl std::error::Error for RouteError {}

/// Who may call a route: what a route-by-role permission test is generated from. The crate checks nothing at run
/// time; the server still has to protect every route.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Access {
    /// Not said yet: [`Table::without_access`] reports it.
    #[default]
    Unset,
    /// Anyone, signed in or not.
    Public,
    /// Callers that hold this permission, a name from the app's catalogue.
    Permission(&'static str),
}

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
    /// Who may call it; [`Route::public`] or [`Route::permission`] says it.
    pub access: Access,
}

impl Route {
    /// A route; `const`, so a [`Table`] can be a `const` or `static`.
    #[must_use]
    pub const fn new(name: &'static str, method: Method, path: &'static str) -> Self {
        Self {
            name,
            method,
            path,
            access: Access::Unset,
        }
    }

    /// The same route, open to anyone.
    #[must_use]
    pub const fn public(mut self) -> Self {
        self.access = Access::Public;
        self
    }

    /// The same route, for callers that hold `permission`.
    ///
    /// ```
    /// use routes::{Method, Route, Table};
    ///
    /// const ROUTES: Table = Table::new(&[
    ///     Route::new("health", Method::Get, "/health").public(),
    ///     Route::new("items", Method::Get, "/items").permission("items.read"),
    /// ]);
    /// // The test an app keeps: every route says who may call it, with a permission that exists.
    /// assert!(ROUTES.without_access(&["items.read"]).is_empty());
    /// ```
    #[must_use]
    pub const fn permission(mut self, permission: &'static str) -> Self {
        self.access = Access::Permission(permission);
        self
    }

    /// The template below `prefix`, for a router mounted there (axum's `nest`): `None` when the route is not under it.
    /// `prefix` is whole segments, with or without a trailing `/`.
    ///
    /// ```
    /// use routes::{Method, Route};
    ///
    /// const ITEM: Route = Route::new("item", Method::Get, "/api/v1/items/{id}");
    /// assert_eq!(ITEM.path_under("/api/v1"), Some("/items/{id}"));
    /// assert_eq!(ITEM.path_under("/api/v1/items/{id}"), Some("/"));
    /// assert_eq!(ITEM.path_under("/api/v"), None);
    /// ```
    #[must_use]
    pub fn path_under(&self, prefix: &str) -> Option<&'static str> {
        let rest = self.path.strip_prefix(prefix.trim_end_matches('/'))?;
        match rest {
            "" => Some("/"),
            _ => rest.starts_with('/').then_some(rest),
        }
    }

    /// Build the path, percent-encoding each value.
    ///
    /// # Errors
    ///
    /// [`RouteError::MissingParam`] when a placeholder has no value, [`RouteError::UnusedParam`] when a value has
    /// no placeholder, [`RouteError::DuplicateParam`] when a name is given twice, [`RouteError::BadTemplate`] when
    /// the template is malformed, [`RouteError::DotSegment`] when the path would hold a `.` or `..` segment.
    pub fn build(&self, params: &[(&str, &str)]) -> Result<String, RouteError> {
        let bad = || RouteError::BadTemplate(self.path.to_owned());
        for (i, (key, _)) in params.iter().enumerate() {
            if params.iter().take(i).any(|(earlier, _)| earlier == key) {
                return Err(RouteError::DuplicateParam((*key).to_owned()));
            }
        }
        let mut out = String::with_capacity(self.path.len());
        let mut used = vec![false; params.len()];
        let mut rest = self.path;
        while let Some(open) = rest.find('{') {
            if rest[..open].contains('}') {
                return Err(bad());
            }
            out.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            let close = after.find('}').ok_or_else(bad)?;
            let token = &after[..close];
            let (name, keep_slash) = token
                .strip_prefix('*')
                .map_or((token, false), |n| (n, true));
            if name.is_empty() || name.contains('{') {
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
        if rest.contains('}') {
            return Err(bad());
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

    /// The routes that are neither public nor guarded by a permission of `catalogue` (a test asserts this is empty).
    #[must_use]
    pub fn without_access(&self, catalogue: &[&str]) -> Vec<&'static str> {
        self.routes
            .iter()
            .filter(|route| match route.access {
                Access::Public => false,
                Access::Permission(permission) => !catalogue.contains(&permission),
                Access::Unset => true,
            })
            .map(|route| route.name)
            .collect()
    }

    /// The table as a TypeScript module, so the TypeScript package loads the same routes and keeps their names and
    /// parameters as types: `export const ROUTES = [...] as const;`. Commit the output and compare it in a test.
    #[must_use]
    pub fn to_typescript(self) -> String {
        self.to_typescript_where(|_| true)
    }

    /// [`Table::to_typescript`] with only the routes `keep` accepts, so internal ones do not ship to the browser.
    /// This is not authorization: the server still has to protect every route.
    #[must_use]
    pub fn to_typescript_where(self, keep: impl Fn(&Route) -> bool) -> String {
        self.to_typescript_as("ROUTES", keep)
    }

    /// [`Table::to_typescript_where`] under another constant name, so two tables can share a TypeScript file or
    /// project. `constant` must be a TypeScript identifier; it is written as given.
    #[must_use]
    pub fn to_typescript_as(self, constant: &str, keep: impl Fn(&Route) -> bool) -> String {
        let mut out = format!(
            "// Generated from the Rust route table (routes::Table::to_typescript). Do not edit.\n\
             export const {constant} = [\n",
        );
        for route in self.routes.iter().filter(|route| keep(route)) {
            // Writing to a String cannot fail. Rust's debug escapes are valid in a TypeScript string.
            let access = match route.access {
                Access::Unset => String::new(),
                Access::Public => ", public: true".to_owned(),
                Access::Permission(permission) => format!(", permission: {permission:?}"),
            };
            let _ = writeln!(
                out,
                "  {{ name: {:?}, method: \"{}\", path: {:?}{access} }},",
                route.name,
                route.method.as_str(),
                route.path
            );
        }
        out.push_str("] as const;\n");
        out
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

    /// Parse `/prefix`, `/`, `https://host`, or `https://host/prefix`; a trailing `/` is dropped, and a query,
    /// fragment, whitespace or control character is refused.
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
        let bad_char = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '?' | '#');
        if text.contains(bad_char) || prefix.starts_with("//") {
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

    /// The reverse of [`Base::join`]: the path from the app root, from a browser pathname or a full link. `None`
    /// when it is outside this base.
    ///
    /// ```
    /// let base = routes::Base::parse("/app/")?;
    /// assert_eq!(base.strip("/app/items/7"), Some("/items/7"));
    /// assert_eq!(base.strip("/other"), None);
    /// # Ok::<(), routes::RouteError>(())
    /// ```
    #[must_use]
    pub fn strip<'a>(&self, path: &'a str) -> Option<&'a str> {
        let after_origin = if self.origin.is_empty() {
            None
        } else {
            path.strip_prefix(self.origin.as_str())
        };
        let local = after_origin.unwrap_or(path);
        let rest = local.strip_prefix(self.prefix.as_str())?;
        if rest.is_empty() && (after_origin.is_some() || !self.prefix.is_empty()) {
            return Some("/");
        }
        rest.starts_with('/').then_some(rest)
    }
}

/// Append a query string to a path or link: each key and value percent-encoded, `?` first, `&` when the URL
/// already has a query. No pairs, no change. The URL must not have a `#` fragment.
///
/// ```
/// let link = routes::with_query("/login", &[("next", "/items?a=1"), ("lang", "uk")]);
/// assert_eq!(link, "/login?next=%2Fitems%3Fa%3D1&lang=uk");
/// ```
#[must_use]
pub fn with_query(url: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = url.to_owned();
    let mut separator = if url.contains('?') { '&' } else { '?' };
    for (key, value) in pairs {
        out.push(separator);
        encode_into(&mut out, key, false);
        out.push('=');
        encode_into(&mut out, value, false);
        separator = '&';
    }
    out
}

/// The path of a named route of a `const` [`Table`], with the name and the parameter names checked at compile time.
///
/// `path!(TABLE, "name", param = value, ...)` gives `Result<String, RouteError>`; a value is anything with
/// `Display`. The only error left for run time is [`RouteError::DotSegment`]. Parameters may come in any order.
///
/// ```
/// use routes::{Method, Route, Table};
/// const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// assert_eq!(routes::path!(ROUTES, "item", id = 7).as_deref(), Ok("/items/7"));
/// ```
///
/// An unknown route name does not compile:
///
/// ```compile_fail,E0080
/// # use routes::{Method, Route, Table};
/// # const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let _ = routes::path!(ROUTES, "itme", id = 7);
/// ```
///
/// Nor does a missing parameter:
///
/// ```compile_fail,E0080
/// # use routes::{Method, Route, Table};
/// # const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let _ = routes::path!(ROUTES, "item");
/// ```
///
/// Nor a misspelt or extra one:
///
/// ```compile_fail,E0080
/// # use routes::{Method, Route, Table};
/// # const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let _ = routes::path!(ROUTES, "item", id = 7, idd = 8);
/// ```
///
/// Nor one given twice:
///
/// ```compile_fail,E0080
/// # use routes::{Method, Route, Table};
/// # const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let _ = routes::path!(ROUTES, "item", id = 7, id = 8);
/// ```
///
/// Nor a route whose template is malformed:
///
/// ```compile_fail,E0080
/// # use routes::{Method, Route, Table};
/// const BAD: Table = Table::new(&[Route::new("x", Method::Get, "/a/{")]);
/// let _ = routes::path!(BAD, "x");
/// ```
#[macro_export]
macro_rules! path {
    ($table:expr, $name:expr $(, $key:ident = $value:expr)* $(,)?) => {{
        const _: () = $crate::__private::check(&$table, $name, &[$(::core::stringify!($key)),*]);
        $table.path(
            $name,
            &[$((::core::stringify!($key), &*::std::string::ToString::to_string(&$value))),*],
        )
    }};
}

/// The link of a named route (the [`Base`] origin and prefix, then the path), checked like [`path!`].
///
/// ```
/// use routes::{Base, Method, Route, Table};
/// const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let base = Base::parse("https://example.com/app/")?;
/// assert_eq!(routes::href!(ROUTES, &base, "item", id = 7)?, "https://example.com/app/items/7");
/// # Ok::<(), routes::RouteError>(())
/// ```
///
/// ```compile_fail,E0080
/// # use routes::{Base, Method, Route, Table};
/// # const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let _ = routes::href!(ROUTES, &Base::root(), "item", uid = 7);
/// ```
#[macro_export]
macro_rules! href {
    ($table:expr, $base:expr, $name:expr $(, $key:ident = $value:expr)* $(,)?) => {
        $crate::path!($table, $name $(, $key = $value)*).map(|path| $crate::Base::join($base, &path))
    };
}

/// The path template of a named route of a `const` [`Table`], as `&'static str`; an unknown name does not compile.
///
/// For a router or an `OpenAPI` annotation, so the path is written in the table only:
/// `.route(routes::template!(ROUTES, "item"), get(item))`,
/// `#[utoipa::path(get, path = routes::template!(ROUTES, "item"))]`.
///
/// ```
/// use routes::{Method, Route, Table};
/// const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// const ITEM: &str = routes::template!(ROUTES, "item");
/// assert_eq!(ITEM, "/items/{id}");
/// ```
///
/// ```compile_fail,E0080
/// # use routes::{Method, Route, Table};
/// # const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
/// let _ = routes::template!(ROUTES, "itme");
/// ```
#[macro_export]
macro_rules! template {
    ($table:expr, $name:expr) => {{
        const TEMPLATE: &str = $crate::__private::template(&$table, $name);
        TEMPLATE
    }};
}

/// The compile-time checks behind the macros; not part of the public API.
#[doc(hidden)]
pub mod __private {
    use super::Table;

    /// The template of the named route; panics (a compile error in a `const`) when there is none.
    #[must_use]
    pub const fn template(table: &Table, name: &str) -> &'static str {
        let mut i = 0;
        while i < table.routes.len() {
            let route = &table.routes[i];
            if same(route.name.as_bytes(), 0, route.name.len(), name) {
                return route.path;
            }
            i += 1;
        }
        panic!("routes: unknown route name");
    }

    /// Panics unless `keys` are exactly the placeholders of the named route.
    pub const fn check(table: &Table, name: &str, keys: &[&str]) {
        let path = template(table, name).as_bytes();
        let mut k = 0;
        while k < keys.len() {
            let mut earlier = 0;
            while earlier < k {
                assert!(
                    !same(keys[earlier].as_bytes(), 0, keys[earlier].len(), keys[k]),
                    "routes: a path parameter is given more than once"
                );
                earlier += 1;
            }
            k += 1;
        }
        let mut from = 0;
        while let Some((start, end)) = placeholder(path, from) {
            let mut k = 0;
            while k < keys.len() && !same(path, start, end, keys[k]) {
                k += 1;
            }
            assert!(k < keys.len(), "routes: a path parameter is missing");
            from = end + 1;
        }
        // Then every key has a placeholder (a count would not do: a template may hold one name twice).
        let mut k = 0;
        while k < keys.len() {
            let mut from = 0;
            loop {
                match placeholder(path, from) {
                    Some((start, end)) if same(path, start, end, keys[k]) => break,
                    Some((_, end)) => from = end + 1,
                    None => panic!("routes: the route has no such path parameter"),
                }
            }
            k += 1;
        }
    }

    /// Whether `bytes[start..end]` is `text`.
    const fn same(bytes: &[u8], start: usize, end: usize, text: &str) -> bool {
        let text = text.as_bytes();
        if end - start != text.len() {
            return false;
        }
        let mut i = 0;
        while i < text.len() {
            if bytes[start + i] != text[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    /// The name range of the next `{name}` or `{*name}` at or after `from`; panics on a malformed template.
    const fn placeholder(path: &[u8], from: usize) -> Option<(usize, usize)> {
        let mut open = from;
        while open < path.len() && path[open] != b'{' {
            assert!(path[open] != b'}', "routes: bad path template");
            open += 1;
        }
        if open >= path.len() {
            return None;
        }
        let mut start = open + 1;
        if start < path.len() && path[start] == b'*' {
            start += 1;
        }
        let mut end = start;
        while end < path.len() && path[end] != b'}' {
            assert!(path[end] != b'{', "routes: bad path template");
            end += 1;
        }
        assert!(end < path.len() && end > start, "routes: bad path template");
        Some((start, end))
    }
}

/// Percent-encode `value` into `out`:unreserved characters stay, everything else becomes `%XX` per UTF-8 byte;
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
