//! What a service's tests ask a table: does the service serve these routes and no others, does each one answer, and
//! did a released route change without the changelog saying so.

use std::fmt::Write as _;

use super::{Access, Route, RouteError, Table};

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
    /// The name is still there with another method or path, or callers now need a permission they did not need.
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
    /// Both sides must cover the same routes. Leave out of `served` what the server adds by itself (automatic `HEAD`
    /// and `OPTIONS`). A source that lists only part of the app, or cannot write a `{*rest}` tail (`OpenAPI`), is
    /// compared with a table of that part.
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
    ///     // Send `route.method` and `path` to the service. Fail on the answer of its "no such route" fallback, which
    ///     // must differ from "no such item" (both are often 404), or send ids of seeded items and expect no 404.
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

    /// The table as a released file: a header line that counts the routes, then one `name METHOD path access` line
    /// each, sorted by name (access is `public`, `unset` or `permission:<name>`). Commit it at each release, and give
    /// it to [`Table::breaking_changes`] until the next one.
    ///
    /// # Errors
    ///
    /// [`RouteError::BadSnapshot`] for a route the file cannot hold: an empty name, one that starts with `#`, a path
    /// that does not start with `/`, or white space in a name, path or permission.
    pub fn snapshot(&self) -> Result<String, RouteError> {
        let mut routes: Vec<&Route> = self.routes().iter().collect();
        routes.sort_by_key(|route| route.name);
        let mut out = format!("{SNAPSHOT_HEADER}{} routes\n", routes.len());
        for route in routes {
            let access = match route.access {
                Access::Unset => "unset".to_owned(),
                Access::Public => "public".to_owned(),
                Access::Permission(permission) => format!("permission:{permission}"),
            };
            let line = format!(
                "{} {} {} {access}",
                route.name,
                route.method.as_str(),
                route.path
            );
            if route.name.starts_with('#') || released_line(&line).is_none() {
                return Err(RouteError::BadSnapshot(line));
            }
            // Writing to a String cannot fail.
            let _ = writeln!(out, "{line}");
        }
        Ok(out)
    }

    /// The released routes (a [`Table::snapshot`]) that were removed, renamed, given another method or path, or closed
    /// to callers that could use them: a public route that now needs a permission, or another permission. A new route
    /// is not a breaking change. Blank lines and lines that start with `#` are skipped.
    ///
    /// # Errors
    ///
    /// [`RouteError::BadSnapshot`] for a missing header, a line that is not `name METHOD path access`, or fewer or
    /// more lines than the header counts, so a damaged or cut file cannot hide a change.
    pub fn breaking_changes(&self, released: &str) -> Result<Vec<Change>, RouteError> {
        let mut lines = released.lines().map(str::trim);
        let header = lines.next().unwrap_or_default();
        let bad_header = || RouteError::BadSnapshot(header.to_owned());
        let count: usize = header
            .strip_prefix(SNAPSHOT_HEADER)
            .and_then(|rest| rest.strip_suffix(" routes"))
            .and_then(|count| count.parse().ok())
            .ok_or_else(bad_header)?;
        let mut seen = 0;
        let mut changes = Vec::new();
        for line in lines {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let [name, method, path, access] =
                released_line(line).ok_or_else(|| RouteError::BadSnapshot(line.to_owned()))?;
            seen += 1;
            let kind = match self.get(name) {
                None => ChangeKind::Removed,
                Some(route)
                    if route.method.as_str() != method
                        || route.path != path
                        || closed(access, route.access) =>
                {
                    ChangeKind::Changed
                }
                Some(_) => continue,
            };
            changes.push(Change {
                name: name.to_owned(),
                kind,
            });
        }
        if seen != count {
            return Err(bad_header());
        }
        Ok(changes)
    }

    /// The [`Table::breaking_changes`] the changelog does not announce. A change is announced by one entry (a list item
    /// or paragraph, wrapped lines included) that names the route in backticks and either starts with `Breaking` or
    /// stands under a `###` heading that does, in the newest section: the first `## ` one, or without any the text up to
    /// its second `# ` heading. A test expects the result to be empty.
    ///
    /// # Errors
    ///
    /// Those of [`Table::breaking_changes`].
    ///
    /// ```
    /// use routes::{Method, Route, Table};
    ///
    /// const ROUTES: Table = Table::new(&[Route::new("things", Method::Get, "/things")]);
    /// let released = "# routes snapshot v1, 1 routes\nitems GET /items unset\n";
    /// assert_eq!(ROUTES.unannounced(released, "## [Unreleased]\n")?.len(), 1);
    /// let changelog = "## [Unreleased]\n\n- Breaking: `items` is now `things`.\n";
    /// assert!(ROUTES.unannounced(released, changelog)?.is_empty());
    /// # Ok::<(), routes::RouteError>(())
    /// ```
    pub fn unannounced(&self, released: &str, changelog: &str) -> Result<Vec<Change>, RouteError> {
        let entries = breaking_entries(changelog);
        let mut changes = self.breaking_changes(released)?;
        changes.retain(|change| {
            let quoted = format!("`{}`", change.name);
            !entries.iter().any(|entry| entry.contains(&quoted))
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

const SNAPSHOT_HEADER: &str = "# routes snapshot v1, ";

/// The `name METHOD path access` fields of a released line.
fn released_line(line: &str) -> Option<[&str; 4]> {
    let fields: Vec<&str> = line.split(' ').collect();
    let fields: [&str; 4] = fields.try_into().ok()?;
    let whole = fields
        .iter()
        .all(|field| !field.is_empty() && !field.contains(char::is_whitespace));
    let [_, _, path, access] = fields;
    let known = matches!(access, "public" | "unset") || access.starts_with("permission:");
    (whole && known && path.starts_with('/')).then_some(fields)
}

/// Whether a caller of the released route may now be refused.
fn closed(released: &str, now: Access) -> bool {
    let Access::Permission(permission) = now else {
        return false;
    };
    released == "public"
        || released
            .strip_prefix("permission:")
            .is_some_and(|before| before != permission)
}

/// The entries of the newest changelog section that are marked as breaking.
fn breaking_entries(changelog: &str) -> Vec<String> {
    let versioned = changelog.lines().any(|line| line.starts_with("## "));
    let mut inside = !versioned;
    let mut titles = 0;
    // The level of the breaking heading the lines stand under.
    let mut under_breaking: Option<usize> = None;
    let mut fenced = false;
    // Each entry with whether it stands under a breaking heading.
    let mut entries: Vec<(bool, String)> = vec![(false, String::new())];
    for line in changelog.lines() {
        let text = line.trim();
        // backticks closed on the same line are inline code, not a fence
        let backticks = text
            .strip_prefix("```")
            .is_some_and(|rest| !rest.trim_start_matches('`').contains('`'));
        if backticks || text.starts_with("~~~") {
            fenced = !fenced;
        }
        if !fenced && line.starts_with("## ") {
            if inside && versioned {
                break;
            }
            inside = true;
        } else if !fenced && line.starts_with("# ") && inside {
            titles += 1;
            if versioned || titles > 1 {
                break;
            }
        }
        if !inside {
            continue;
        }
        if let Some((level, title)) = heading(text).filter(|_| !fenced) {
            // a subsection of a breaking section stays under it
            if under_breaking.is_none_or(|open| level <= open) {
                under_breaking = (level >= 3 && says_breaking(title)).then_some(level);
            }
            entries.push((under_breaking.is_some(), String::new()));
            continue;
        }
        let item = list_item(text);
        if text.is_empty() || item.is_some() {
            entries.push((under_breaking.is_some(), String::new()));
        }
        if let Some((_, entry)) = entries.last_mut() {
            entry.push_str(item.unwrap_or(text));
            entry.push(' ');
        }
    }
    entries
        .into_iter()
        .filter(|(marked, entry)| *marked || says_breaking(entry))
        .map(|(_, entry)| entry)
        .collect()
}

/// The level and title of a heading line; `#42` is not one.
fn heading(line: &str) -> Option<(usize, &str)> {
    let rest = line.trim_start_matches('#');
    let level = line.len() - rest.len();
    (level > 0 && (rest.is_empty() || rest.starts_with([' ', '\t'])))
        .then(|| (level, rest.trim_start()))
}

/// The text of a list item: `-`, `*`, `+`, `1.` or `1)`.
fn list_item(line: &str) -> Option<&str> {
    let numbered = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let marks: &[char] = if numbered.len() < line.len() {
        &['.', ')']
    } else {
        &['-', '*', '+']
    };
    numbered.strip_prefix(marks)?.strip_prefix(' ')
}

/// Whether an entry or heading starts with the word `Breaking`, emphasis aside.
fn says_breaking(text: &str) -> bool {
    let text = text
        .trim_start_matches(['*', '_', ' '])
        .to_ascii_lowercase();
    text.strip_prefix("breaking")
        .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
}
