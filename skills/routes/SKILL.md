---
name: routes
description: Use the routes Rust crate (and its TypeScript twin) to declare every URL of a web app once, by name, and build links with a prefix and origin. Use when a Rust or Vue app depends on routes, or when you add or change a route, a link or an API URL in one.
compatibility: routes 0.3 (git tag v0.3.0), Rust 1.85 or newer
---

# routes

routes is a small library: a table of named routes and a base (prefix and origin). The README ("Use", "TypeScript
package"), `docs/guide.md` and the crate docs are the reference.

## When to use

- `Cargo.toml` lists `routes` (a git dependency pinned to a tag), or `package.json` lists `@evocaslab/routes`: build
  URLs through the table, never from string literals.
- You add a route, a link, a redirect or an API call to such an app.

## Steps

1. Add the dependency as the README "Install" section shows (`evocaslab-routes` from crates.io, `@evocaslab/routes`
   from npm); to depend on the git repository instead, pin a `tag`, never a branch (`docs/guide.md` "Install notes").
2. Declare each route once: `Route::new("item", Method::Get, "/api/v1/items/{id}")` in one `Table`; `{*rest}` takes a
   tail that keeps its `/`.
3. Build a path with `routes::path!(TABLE, "item", id = value)`, a full link with
   `routes::href!(TABLE, &base, "item", id = value)` where `base = Base::parse("https://host/prefix/")?`: a wrong name
   or parameter does not compile. Use `table.path(name, params)` only when the name is known at run time. Values are
   percent-encoded for you.
4. A value that would make a `.` or `..` segment (and, for run-time names, a wrong name or parameter set) is a
   `RouteError`: handle it, do not unwrap it in a request path.
5. Register each handler with `.route(routes::template!(TABLE, "item"), ...)`, and the same expression in
   `#[utoipa::path(path = ...)]`; in a test assert `table.duplicate_names()` is empty.
6. In a Vue/Vite app use `Table` and `createApiUrl(table, import.meta.env.BASE_URL)` from `@evocaslab/routes`, with the
   table that Rust exports (`Table::to_typescript`) when there is a Rust server.

7. To go from a path to a route (a current menu item, a link to read), use `match_path` / `is_current` (TypeScript
   `match` / `isCurrent`) after `base.strip(pathname)`; do not write a second parser.

8. For the app's own public address (invite links, mail, `Origin` checks) use `PublicUrl`, `OriginSet` and
   `Origin::of_request` (`docs/guide.md` "The public address"); never build a link from a `Host` header.

9. In a server, keep the three tests of `docs/guide.md` "Contract and drift tests" (`drift`, `probes`, `unannounced`). When you
   remove, rename, move or close a released route, write a changelog entry that starts with "Breaking" and names it in backticks;
   do not rewrite `routes.released` to silence the test.

## Rules

- Do not copy routes' code into the app and do not patch it with `[patch]`: a fix is a new routes release.
- To upgrade, change the tag and read `CHANGELOG.md` between the two tags, the Migration lines first.
- This skill only edits the app's own files and `Cargo.toml`; it runs no scripts and fetches nothing.
