---
name: routes
description: Use the routes Rust crate (and its TypeScript twin) to declare every URL of a web app once, by name, and build links with a prefix and origin. Use when a Rust or Vue app depends on routes, or when you add or change a route, a link or an API URL in one.
compatibility: routes 0.1 (git tag v0.1.0), Rust 1.85 or newer
---

# routes

routes is a small library: a table of named routes and a base (prefix and origin). The README ("Use", "TypeScript
package") and the crate docs are the reference.

## When to use

- `Cargo.toml` lists `routes` (a git dependency pinned to a tag), or `package.json` lists `@evocaslab/routes`: build
  URLs through the table, never from string literals.
- You add a route, a link, a redirect or an API call to such an app.

## Steps

1. Add the dependency as the README "Install" section shows: a git `tag`, never a branch.
2. Declare each route once: `Route::new("item", Method::Get, "/api/v1/items/{id}")` in one `Table`; `{*rest}` takes a
   tail that keeps its `/`.
3. Build a path with `table.path(name, &[("id", value)])`, a full link with `table.href(&base, name, params)` where
   `base = Base::parse("https://host/prefix/")?`. Values are percent-encoded for you.
4. A wrong name or parameter set, or a value that would make a `.` or `..` segment, is a `RouteError`: handle it,
   do not unwrap it in a request path.
5. Register the router from `table.routes()`; in a test assert `table.duplicate_names()` is empty.
6. In a Vue/Vite app use `Table` and `createApiUrl(table, import.meta.env.BASE_URL)` from `@evocaslab/routes`.

## Rules

- Do not copy routes' code into the app and do not patch it with `[patch]`: a fix is a new routes release.
- To upgrade, change the tag and read `CHANGELOG.md` between the two tags, the Migration lines first.
- This skill only edits the app's own files and `Cargo.toml`; it runs no scripts and fetches nothing.
