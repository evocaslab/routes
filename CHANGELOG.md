# Changelog

All notable changes to this library. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions: [SemVer](https://semver.org/) (breaking = major, minor while `0.x`).
Every major version carries a __Migration__ line: what a consumer changes to upgrade.

## [Unreleased]

### Added: logo

- A logo (a letter mark in the family colours), favicon and icon files, built from `brand/brand.yaml`.

### Added

- `OriginSet::drift` (`OriginDrift`) and `OriginSet::urls`: compare configured public addresses against DNS record or
  tunnel hostnames (`missing` addresses and `unused` entries), with no I/O.
- `evocaslab-routes-store` (`crates/routes-store/`), an optional crate: the `routes_public_origin` table
  (`SCHEMA_SQL`, copied into the app's own migrations), an `OriginStore` trait and `PgOriginStore` on `anchor`, with
  one canonical address per scope enforced by the database and `origin_set(scope)` building the core `OriginSet`.
  The core crate gains no dependency.

### Changed

- The documentation is now under CC BY 4.0; code, schemas and examples stay `MIT OR Apache-2.0`. The name and icon are
  not licensed (`TRADEMARKS.md`). `REUSE.toml` says which file is which.

### Fixed

- `Base::strip` (Rust) and `Base.strip` (TypeScript) now return `"/"` when stripping an origin-only base from its own
  origin (such as `Base.parse("https://example.com").strip("https://example.com")`), matching a base with a prefix.
- `Base::parse` (Rust) and `Base.parse` (TypeScript) now refuse any whitespace or control character (such as a tab,
  line break or NUL) in the origin or prefix with `RouteError::BadBase` (`"bad-base"`).
- TypeScript `Base.parse` no longer takes quadratic time on a base with a long run of `/` inside it.
- Contract check: a line that starts with an issue number (`#42`), a `#` line in a code block or a subheading under
  "Breaking" no longer hides an announced change.
- `check_url_literals.py --against`: a renamed file keeps its old baseline line only; it no longer gets a new one.
- `check_url_literals.py`: an `[[exclude]]` that matches no tracked source file is named as a `skip-unused` warning;
  before, nothing reported it. The exit code is unchanged.

## [0.3.0] - 2026-12-15

### Added

- `PublicUrl` and `Origin`: a strictly parsed public address (`https`, or `http` for this machine unless `Http::Any`),
  its `Base` for links, and `is_within` for a passkey domain.
- `Origin::of_request`: the origin a request was made to; forwarded headers are read from trusted proxies only.
- `OriginSet`: a main address and aliases, with the configured one for a request and an `Origin` header check.
- TypeScript: `originFromLocation()`.
- `Route::public` and `Route::permission` (the `access` field), with `Table::without_access` (TypeScript
  `withoutAccess`) to test that every route says who may call it.
- URL-literal ratchet: a `prefixes` key counts template literals such as `` `${API}items` ``. The example config now
  counts written-out `http://` and `https://` addresses too.
- `Table::drift` (the table against what a service serves) and `Table::probes` (a request per route for a smoke test).
- `Table::snapshot`, `Table::breaking_changes` and `Table::unannounced`: a removed, renamed, moved or newly guarded
  route fails a test until a changelog entry marked "Breaking" names it. New error `RouteError::BadSnapshot`.
- `OriginSet::links`: one path on every address, for OAuth redirect URIs.
- `Route::path_under`: a template below a prefix, for a nested router.
- `Table::to_typescript_as`: the export under another constant name.

### Changed

- TypeScript: `createApiUrl(table, "")` builds paths from the root instead of throwing.

- URL-literal ratchet: `#[cfg(test)]` modules in `.rs` files are not counted. After copying the new script, run
  `--lower` once.

## [0.2.0] - 2026-12-14

__Migration__ (TypeScript): a table written inline in `new Table([...])`, or declared `as const`, is now type-checked.
Where the name is a run-time `string`, type the table as `Table` (or its routes as `readonly Route[]`). Rust code needs
no change.

### Added

- Path matching: `Table::match_path` (TypeScript `match`) gives the route and its decoded parameters, `is_current`
  (`isCurrent`) marks the current page, `Base::strip` takes the prefix and origin off.
- `Table::to_typescript_where`: an export without the routes the browser should not list (not authorization).
- `path!`, `href!` and `template!`: an unknown route name or a missing, extra or repeated path parameter is a compile
  error. No new dependency.
- TypeScript: route names and path parameters are checked by the type checker for tables known at compile time.
- `Table::to_typescript()`: the Rust table as a TypeScript module, so both sides share one list.
- `with_query` (Rust) and `withQuery` (TypeScript): an encoded query string.
- `examples/openapi.rs`: `template!` in `axum` and `utoipa`, and a test that compares a table with `openapi.json`.
- `fixtures/`: cases that the Rust and TypeScript tests both run; the gate runs the TypeScript checks.

### Changed

- A parameter given twice is `RouteError::DuplicateParam` (it was `UnusedParam`).
- A stray or nested brace in a template is `RouteError::BadTemplate` in both languages.
- The manifests no longer forbid publishing: `evocaslab-routes` (library `routes`) and `@evocaslab/routes` each carry
  their license files. This release is delivered as a git tag; nothing is on crates.io or npm yet.

## [0.1.0] - 2026-12-14

First release.

### Added

- `Route`, `Table`, `Method`, `Base`, `RouteError`: a named-route registry that builds percent-encoded paths and
  prefix/origin-joined links, no panics.
- A path that would hold a `.` or `..` segment is refused (`RouteError::DotSegment`).
- `ts/`: the TypeScript twin (`Table`, `Base`, `buildPath`, `createApiUrl`, `RouteError`).
- `scripts/quality/check_url_literals.py`: the URL-literal ratchet, configured by `url-literals.toml`.
- Dual license `MIT OR Apache-2.0`.

[Unreleased]: https://github.com/evocaslab/routes/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/evocaslab/routes/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/evocaslab/routes/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/evocaslab/routes/releases/tag/v0.1.0
