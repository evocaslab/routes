//! What a service's tests ask a table: does the service serve these routes and no others, does each one answer, and
//! did a released route change without the changelog saying so.

use std::fmt::Write as _;

use super::{Route, RouteError, Table};

/// How a table and the routes a service serves differ ([`Table::drift`]).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub struct Drift {
    /// Names of the routes in the table that the service does not serve.
    pub unserved: Vec<&'static str>,
    /// `METHOD path` served by the service and missing from the table.
    pub undeclared: Vec<String>,
}

impl Drift {
    /// Whether the table and the service agree.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.unserved.is_empty() && self.undeclared.is_empty()
    }
}

/// What happened to a released route.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ChangeKind {
    /// No route has this name now: it was removed or renamed.
    Removed,
    /// The name is still there with another method or path.
    Changed,
}

/// One breaking change since the released table ([`Table::breaking_changes`]).
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Change {
    /// The released name of the route.
    pub name: String,
    /// What happened to it.
    pub kind: ChangeKind,
}

impl Table {
    /// Compare the table with what a service serves, as `(method, path template)` pairs: from its `openapi.json`, its
    /// router's own list, or a proxy's configuration. Templates are compared as written, placeholder names included;
    /// the method's case does not matter.
    ///
    /// ```
    /// use routes::{Method, Route, Table};
    ///
    /// const ROUTES: Table = Table::new(&[Route::new("items", Method::Get, "/items")]);
    /// assert!(ROUTES.drift([("get", "/items")]).is_empty());
    /// let drift = ROUTES.drift([("post", "/items")]);
    /// assert_eq!((drift.unserved, drift.undeclared), (vec!["items"], vec!["POST /items".to_owned()]));
    /// ```
    #[must_use]
    pub fn drift<'a>(&self, served: impl IntoIterator<Item = (&'a str, &'a str)>) -> Drift {
        let served: Vec<(String, &str)> = served
            .into_iter()
            .map(|(method, path)| (method.to_ascii_uppercase(), path))
            .collect();
        let declared = |method: &str, path: &str| {
            self.routes()
                .iter()
                .any(|route| route.method.as_str() == method && route.path == path)
        };
        Drift {
            unserved: self
                .routes()
                .iter()
                .filter(|route| {
                    !served.iter().any(|(method, path)| {
                        method == route.method.as_str() && *path == route.path
                    })
                })
                .map(|route| route.name)
                .collect(),
            undeclared: served
                .iter()
                .filter(|(method, path)| !declared(method, path))
                .map(|(method, path)| format!("{method} {path}"))
                .collect(),
        }
    }

    /// A concrete path for every route, for a smoke test that sends each one to the service: `sample` gives the value
    /// of a placeholder, by route and placeholder name.
    ///
    /// # Errors
    ///
    /// The errors of [`Route::build`]: a malformed template, or a sample that makes a `.` or `..` segment.
    ///
    /// ```
    /// use routes::{Method, Route, Table};
    ///
    /// const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/items/{id}")]);
    /// for (route, path) in ROUTES.probes(|_route, _param| "1".to_owned())? {
    ///     // Send `route.method` and `path` to the service, and fail on its "no such route" answer.
    ///     assert_eq!((route.name, path.as_str()), ("item", "/items/1"));
    /// }
    /// # Ok::<(), routes::RouteError>(())
    /// ```
    pub fn probes(
        &self,
        sample: impl Fn(&Route, &str) -> String,
    ) -> Result<Vec<(&'static Route, String)>, RouteError> {
        self.routes()
            .iter()
            .map(|route| {
                let values: Vec<(&str, String)> = placeholders(route.path)
                    .into_iter()
                    .map(|name| (name, sample(route, name)))
                    .collect();
                let params: Vec<(&str, &str)> = values
                    .iter()
                    .map(|(name, value)| (*name, value.as_str()))
                    .collect();
                Ok((route, route.build(&params)?))
            })
            .collect()
    }

    /// The table as `name METHOD path` lines, sorted: commit it at each release, and give it to
    /// [`Table::breaking_changes`] until the next one.
    #[must_use]
    pub fn snapshot(&self) -> String {
        let mut routes: Vec<&Route> = self.routes().iter().collect();
        routes.sort_by_key(|route| route.name);
        let mut out = String::new();
        for route in routes {
            // Writing to a String cannot fail.
            let _ = writeln!(
                out,
                "{} {} {}",
                route.name,
                route.method.as_str(),
                route.path
            );
        }
        out
    }

    /// The released routes (a [`Table::snapshot`]) that were removed, renamed, or given another method or path. A new
    /// route is not a breaking change. Blank lines and lines that start with `#` are skipped.
    ///
    /// # Errors
    ///
    /// [`RouteError::BadSnapshot`] for a line that is not `name METHOD path`, so a damaged file cannot hide a change.
    pub fn breaking_changes(&self, released: &str) -> Result<Vec<Change>, RouteError> {
        let mut changes = Vec::new();
        for line in released.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.rsplitn(3, ' ');
            let (Some(path), Some(method), Some(name)) = (parts.next(), parts.next(), parts.next())
            else {
                return Err(RouteError::BadSnapshot(line.to_owned()));
            };
            if !path.starts_with('/') {
                return Err(RouteError::BadSnapshot(line.to_owned()));
            }
            let kind = match self.get(name) {
                None => ChangeKind::Removed,
                Some(route) if route.method.as_str() != method || route.path != path => {
                    ChangeKind::Changed
                }
                Some(_) => continue,
            };
            changes.push(Change {
                name: name.to_owned(),
                kind,
            });
        }
        Ok(changes)
    }

    /// The [`Table::breaking_changes`] the changelog does not announce. A change is announced by one entry (a list item
    /// or paragraph, wrapped lines included) that says `breaking` and names the route in backticks, in the newest
    /// section: the first `## ` one, or the whole text when it has none. A test expects the result to be empty.
    ///
    /// # Errors
    ///
    /// Those of [`Table::breaking_changes`].
    ///
    /// ```
    /// use routes::{Method, Route, Table};
    ///
    /// const ROUTES: Table = Table::new(&[Route::new("things", Method::Get, "/things")]);
    /// let released = "items GET /items\n";
    /// assert_eq!(ROUTES.unannounced(released, "## [Unreleased]\n")?.len(), 1);
    /// let changelog = "## [Unreleased]\n\n- Breaking: `items` is now `things`.\n";
    /// assert!(ROUTES.unannounced(released, changelog)?.is_empty());
    /// # Ok::<(), routes::RouteError>(())
    /// ```
    pub fn unannounced(&self, released: &str, changelog: &str) -> Result<Vec<Change>, RouteError> {
        let entries = newest_entries(changelog);
        let mut changes = self.breaking_changes(released)?;
        changes.retain(|change| {
            let quoted = format!("`{}`", change.name);
            !entries
                .iter()
                .any(|entry| entry.contains(&quoted) && entry.to_lowercase().contains("breaking"))
        });
        Ok(changes)
    }
}

/// The placeholder names of a template, each once, in order.
fn placeholders(template: &str) -> Vec<&str> {
    let mut names = Vec::new();
    for part in template.split('{').skip(1) {
        let Some((token, _)) = part.split_once('}') else {
            continue;
        };
        let name = token.strip_prefix('*').unwrap_or(token);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The list items and paragraphs of the first `## ` section (of everything, with no such heading).
fn newest_entries(changelog: &str) -> Vec<String> {
    let sectioned = changelog.lines().any(|line| line.starts_with("## "));
    let mut inside = !sectioned;
    let mut entries = vec![String::new()];
    for line in changelog.lines() {
        if line.starts_with("## ") {
            if inside && sectioned {
                break;
            }
            inside = true;
        }
        if !inside {
            continue;
        }
        let text = line.trim();
        let starts_entry = text.is_empty()
            || text.starts_with('#')
            || text.starts_with("- ")
            || text.starts_with("* ");
        if starts_entry {
            entries.push(String::new());
        }
        if let Some(entry) = entries.last_mut() {
            entry.push_str(text);
            entry.push(' ');
        }
    }
    entries
}
