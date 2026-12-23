//! From a path back to the route: the reverse of [`Table::path`].

use super::{Route, Table};

/// What [`Table::match_path`] found.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub struct Matched {
    /// The route whose template fits the path.
    pub route: &'static Route,
    /// The placeholder values, percent-decoded, in template order.
    pub params: Vec<(&'static str, String)>,
}

impl Matched {
    /// The value of one placeholder.
    #[must_use]
    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.as_str())
    }
}

impl Table {
    /// The route whose template fits a path from the app root, with its decoded parameters.
    ///
    /// A query or fragment is ignored; a mount prefix is not (remove it with [`Base::strip`](super::Base::strip)).
    /// The method is not looked at. The rules, the same as in the TypeScript package:
    ///
    /// - `{param}` takes a non-empty part of one segment, `{*rest}` a non-empty tail; values are percent-decoded.
    /// - Template text is compared as written, a trailing `/` included.
    /// - No match for a `.` or `..` segment (also written `%2E`), a bad `%` escape or a value that is not UTF-8.
    /// - When several templates fit, they are compared segment by segment from the left: fixed text beats text mixed
    ///   with a placeholder, which beats `{param}`, which beats `{*rest}`. Equal ones: the first declared wins.
    ///
    /// ```
    /// use routes::{Method, Route, Table};
    /// const ROUTES: Table = Table::new(&[
    ///     Route::new("item", Method::Get, "/items/{id}"),
    ///     Route::new("new-item", Method::Get, "/items/new"),
    /// ]);
    /// let found = ROUTES.match_path("/items/a%20b?tab=1").map(|m| (m.route.name, m.param("id").map(str::to_owned)));
    /// assert_eq!(found, Some(("item", Some("a b".to_owned()))));
    /// assert_eq!(ROUTES.match_path("/items/new").map(|m| m.route.name), Some("new-item"));
    /// ```
    #[must_use]
    pub fn match_path(&self, path: &str) -> Option<Matched> {
        let path = path.split(['?', '#']).next().unwrap_or_default();
        if path.split('/').any(|segment| decode(segment).is_none()) || has_dot_segment(path) {
            return None;
        }
        let mut best: Option<(Vec<u8>, Matched)> = None;
        for route in self.routes() {
            let mut params = Vec::new();
            if !capture(route.path, path, &mut params) {
                continue;
            }
            let rank = rank(route.path);
            if best.as_ref().is_none_or(|(top, _)| rank > *top) {
                best = Some((rank, Matched { route, params }));
            }
        }
        best.map(|(_, matched)| matched)
    }

    /// Whether `path` is the page of the route `name` (for marking the current link in a menu): the route
    /// [`Table::match_path`] finds has the same template.
    #[must_use]
    pub fn is_current(&self, path: &str, name: &str) -> bool {
        self.match_path(path)
            .zip(self.get(name))
            .is_some_and(|(matched, route)| matched.route.path == route.path)
    }
}

/// Fit `path` to `template`, pushing the values onto `found`. A malformed template fits nothing.
fn capture(template: &'static str, path: &str, found: &mut Vec<(&'static str, String)>) -> bool {
    let Some((literal, after)) = template.split_once('{') else {
        return !template.contains('}') && template == path;
    };
    let Some(path) = path.strip_prefix(literal) else {
        return false;
    };
    let Some((token, tail)) = after.split_once('}') else {
        return false;
    };
    let (name, keep_slash) = token
        .strip_prefix('*')
        .map_or((token, false), |name| (name, true));
    if literal.contains('}') || name.is_empty() || name.contains('{') {
        return false;
    }
    let limit = if keep_slash {
        path.len()
    } else {
        path.find('/').unwrap_or(path.len())
    };
    let next_literal = tail.split('{').next().unwrap_or_default();
    // Shortest value first, backtracking when the rest of the template does not fit.
    for end in 1..=limit {
        let Some((raw, left)) = path.split_at_checked(end) else {
            continue;
        };
        if (tail.is_empty() && !left.is_empty()) || !left.starts_with(next_literal) {
            continue;
        }
        let Some(value) = decode(raw) else {
            continue;
        };
        // A tail must be a value that `Table::path` accepts.
        if keep_slash && value.split('/').any(|part| matches!(part, "." | "..")) {
            continue;
        }
        let earlier = found.iter().find(|(key, _)| *key == name);
        if earlier.is_some_and(|(_, other)| *other != value) {
            continue;
        }
        let added = earlier.is_none();
        if added {
            found.push((name, value));
        }
        if capture(tail, left, found) {
            return true;
        }
        if added {
            found.pop();
        }
    }
    false
}

/// How specific a template is, segment by segment: a greater value wins.
fn rank(template: &str) -> Vec<u8> {
    template
        .split('/')
        .map(|segment| {
            if segment.contains("{*") {
                0
            } else if !segment.contains('{') {
                3
            } else if segment.starts_with('{') && segment.find('}') == Some(segment.len() - 1) {
                1
            } else {
                2
            }
        })
        .collect()
}

/// Whether a segment of the raw path is `.` or `..` once decoded.
fn has_dot_segment(path: &str) -> bool {
    path.split('/')
        .any(|segment| decode(segment).is_some_and(|text| text == "." || text == ".."))
}

/// Percent-decode; `None` for a bad escape or bytes that are not UTF-8.
fn decode(raw: &str) -> Option<String> {
    let mut out = Vec::with_capacity(raw.len());
    let mut bytes = raw.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            let (high, low) = (digit()?, digit()?);
            out.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use crate::{Method, Route, Table};

    #[test]
    fn rejects_empty_placeholder_name() {
        const ROUTES: Table = Table::new(&[Route::new("empty", Method::Get, "/items/{}")]);
        assert_eq!(ROUTES.match_path("/items/abc"), None);
    }
}
