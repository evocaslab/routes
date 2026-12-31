# routes

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/generated/wordmark-dark.svg">
  <img alt="routes logo" src="brand/generated/wordmark.svg" height="56">
</picture>

Named routes for Rust and TypeScript: every path is declared once and asked for by name. Docs:
<https://docs.evocaslab.com/routes/>.

<!-- dossier:readme-badges:start -->

[![CI](https://github.com/evocaslab/routes/actions/workflows/check.yml/badge.svg)](https://github.com/evocaslab/routes/actions/workflows/check.yml) [![Release](https://img.shields.io/github/v/tag/evocaslab/routes?sort=semver&label=release)](https://github.com/evocaslab/routes/tags) [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/evocaslab/routes/blob/HEAD/LICENSE) ![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue) [![Docs](https://img.shields.io/badge/docs-site-blue)](https://docs.evocaslab.com/routes/)

<!-- dossier:readme-badges:end -->

Status: beta. Releases are tagged `v0.x`, so a minor version may break the API; [CHANGELOG.md](CHANGELOG.md) marks
breaking changes with a **Migration** line. How it is built: [ARCHITECTURE.md](ARCHITECTURE.md). Why it is so:
[decision records](docs/decisions/).

Why this project exists and what to use instead: [WHY.md](WHY.md).

## Install

The packages are [`evocaslab-routes`](https://crates.io/crates/evocaslab-routes) (Rust, `use routes::`) and
[`@evocaslab/routes`](https://www.npmjs.com/package/@evocaslab/routes) (TypeScript):

```toml
[dependencies]
routes = { package = "evocaslab-routes", version = "0.3" }
```

```bash
pnpm add @evocaslab/routes
```

The npm package is TypeScript source. A bundler such as Vite compiles it; plain `node` refuses TypeScript inside
`node_modules`. To run a single file outside a bundler: `pnpm dlx tsx links.ts`.

Each release is also a git tag `vX.Y.Z`; to depend on the repository instead, pin a tag, never a branch, and keep
`version` next to it (without it `cargo-deny` reports a wildcard):

```toml
routes = { package = "evocaslab-routes", version = "0.3", git = "https://github.com/evocaslab/routes", tag = "v0.3.0" }
```

## In plain words

Web apps often repeat the same URL paths in both the Rust server and the TypeScript frontend, so changing a path in one place can silently break links or API calls in the other. **routes** acts like one shared phonebook: you declare every address once in a single table, and both the server and the web app ask for links by name instead of typing raw URL strings. The Rust table can also export the matching TypeScript module, so both sides stay in sync. Use it when you run a Rust web service with a TypeScript frontend or want checked links across your app; skip it for a small script or static page with only a couple of fixed URLs.

For example, instead of writing `"/api/v1/items/" + id` in several places, you register `"item"` once as `"/api/v1/items/{id}"` and ask for `"item"` with `id = 7` to get `"/api/v1/items/7"` in both Rust and TypeScript.

## Use

Declare every route once, ask for it by name:

```rust
use routes::{Base, Method, Route, Table};

const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/api/v1/items/{id}")]);

fn main() -> Result<(), routes::RouteError> {
    assert_eq!(ROUTES.path("item", &[("id", "a b")])?, "/api/v1/items/a%20b");
    // An app under /app/ or behind a tunnel: the prefix and origin are applied in one place.
    let base = Base::parse("https://example.com/app/")?;
    assert_eq!(ROUTES.href(&base, "item", &[("id", "1")])?, "https://example.com/app/api/v1/items/1");
    Ok(())
}
```

`{*rest}` takes a tail that keeps its `/`. Every value is percent-encoded; a missing, unused, repeated or unknown name
is a `RouteError`, never a panic, and so is a path that would hold a `.` or `..` segment. `Table::routes()` lists the
table; `duplicate_names()` is for a test. `routes::with_query(&url, &[("next", "/a?b=1")])` appends an encoded query.

More in [examples/](examples) (`cargo run --example links`) and `cargo doc --open`.

More in the [guide](docs/guide.md). It follows `main`: `OriginSet::drift`, `OriginSet::urls` and the `routes-store`
crate are not in 0.3.0.

- [From a path back to the route](docs/guide.md#from-a-path-back-to-the-route)
- [Who may call a route](docs/guide.md#who-may-call-a-route)
- [The public address](docs/guide.md#the-public-address)
- [Checked at compile time](docs/guide.md#checked-at-compile-time)
- [Routers and `OpenAPI`](docs/guide.md#routers-and-openapi)
- [Contract and drift tests](docs/guide.md#contract-and-drift-tests)

## Do not use it if

- Only Rust needs the paths and you use axum: `TypedPath` in [axum-extra](https://docs.rs/axum-extra) gives each path its
  own type, checked by the compiler, with no table of names.
- You want request and response bodies typed in the frontend too: generate a client from an OpenAPI description (for
  example [utoipa](https://docs.rs/utoipa) with [openapi-typescript](https://openapi-ts.dev/)). That is the more usual
  way, and it does more. `routes` covers paths, methods and parameter names, not payloads.
- The app has a couple of fixed URLs: a constant per path is enough.
- You need a stable API: releases are `0.x`, so a minor version may break it.

## TypeScript package

`ts/` (`@evocaslab/routes`) has the same registry shape for Vue/Vite web apps, with the same encoding rules (the tests
pin the same expected strings):

```ts
import { Table, createApiUrl } from "@evocaslab/routes";

const table = new Table([{ name: "item", method: "GET", path: "/api/v1/items/{id}" }]);
const apiUrl = createApiUrl(table, import.meta.env.BASE_URL); // "/app/" or "https://host/app"
apiUrl("item", { id: "a b" }); // "/app/api/v1/items/a%20b"
```

A wrong name or parameter set, or a `.` or `..` segment, throws `RouteError`. For a table written inline in
`new Table([...])` or declared `as const`, the type checker refuses them too:

```ts
apiUrl("itme", { id: 1 });
// error TS2345: Argument of type '"itme"' is not assignable to parameter of type '"item"'.
apiUrl("item", { idd: 1 });
// error TS2353: Object literal may only specify known properties, and 'idd' does not exist in type ...
```

A table typed `readonly Route[]` (or `Table` without a type argument) takes any string. `withQuery(url, params)`
appends an encoded query.

One table for both languages: `ROUTES.to_typescript()` in Rust returns a module `export const ROUTES = [...] as const`;
write it to a file in the web app, keep it current with a test that compares the file with the call, and pass it to
`new Table(ROUTES)`. `ROUTES.to_typescript_where(|route| ...)` leaves routes out, so internal ones do not ship to the
browser; it is not authorization, the server still protects every route. `to_typescript_as("ADMIN_ROUTES", |_| true)`
names the constant of a second table. The file is not formatted to any formatter's settings: list it in
`.prettierignore` (or its like), or the comparison fails after a format. The shared cases both test suites run are in
[fixtures/](fixtures). `just q-check` runs the TypeScript lint, type check,
tests and `pnpm audit` (needs Node and pnpm).

## URL-literal ratchet

`scripts/quality/check_url_literals.py` counts quoted path literals (`"/api/..."`, `"https://..."` when the schemes
are among the `roots`, and `` `${API}...` `` for the `prefixes` you list) outside the registry files and Rust `#[cfg(test)]` modules, and
compares each file with a committed baseline: a file above its count fails, a file below it needs `--lower`, so the
count only goes down. Copy the script into a consumer's `scripts/quality/`, copy
[docs/url-literals.example.toml](docs/url-literals.example.toml) to `scripts/quality/url-literals.toml` (roots,
registry files and other exclusions with reasons), run `--lower` once to record the baseline, then run
`scripts/quality/check_url_literals.py --against origin/main` as a gate stage. An exclusion that matches no tracked
source file is named as a `skip-unused` warning, so a stale one can be removed. `--format check-result` also prints
[`check-result/1`](https://github.com/evocaslab/ommascore/blob/main/docs/spec.md) records on stdout; the exit code is 0
when clean, 1 on a finding and 2 when nothing could be checked.

## Use with AI agents

The repo ships one agent skill,
[skills/routes/SKILL.md](skills/routes/SKILL.md): how an agent declares
routes and builds links with routes. It runs no scripts and fetches nothing. Copy the `skills/routes` folder into your
agent's skills directory (for Claude Code, `.claude/skills/`) to use it. This repo's own rules for agents are in
[AGENTS.md](AGENTS.md). The goals the library serves are in
[docs/user-stories.md](docs/user-stories.md); the name and voice are in
[BRAND.md](BRAND.md).

## Upgrading

1. Change the version in your `Cargo.toml` or `package.json` and update the lockfile.
2. Read [CHANGELOG.md](CHANGELOG.md) between the two versions, the **Migration** lines first.
3. Run your tests; if they fail, stay on the old version and open an issue.

A fix needed in the library is a branch here and a new patch release, never a `[patch]` in the consumer.

## License

Code, schemas and examples: `MIT OR Apache-2.0`, at your option:
[LICENSE](LICENSE). Documentation: CC BY 4.0. The name and logo are not
licensed; see [TRADEMARKS.md](TRADEMARKS.md). Which file has which
licence: [REUSE.toml](REUSE.toml). Contributions:
[CONTRIBUTING.md](CONTRIBUTING.md). Report a vulnerability as
[SECURITY.md](SECURITY.md) says.

## Develop

```bash
bash scripts/setup/setup-just.sh   # first time on a machine without `just` (needs uv)
just setup-all   # tools, hooks (needs uv, rustup, node, pnpm, gh auth login; cargo-deny, cargo-semver-checks via `cargo install --locked`)
just q-fast      # edit loop
just q-check     # full gate: fmt, clippy -D warnings, doc, tests (a throwaway Postgres in Docker for routes-store), cargo-deny, TypeScript, script checks
just ts-check    # TypeScript only: install, ESLint, type check (`ts-test`, `ts-audit`: tests, advisories)
just release 0.3.0        # on a clean main with a green gate: tag v0.3.0 (add `push` to push it)
```

CI also builds each crate's library on its `rust-version` (`.github/workflows/msrv.yml`: when a manifest or the lockfile
changes, and weekly).

Publishing to crates.io and npm: [CONTRIBUTING.md](CONTRIBUTING.md#publishing-to-the-registries).

## Needs

Generated from `needs.yaml` (`needs render`).

<!-- needs:begin (generated by scripts/needs.py render; do not edit) -->
| Need | Contexts | Level | Why |
| --- | --- | --- | --- |
| `git` (tool) | develop, release | required | version control and worktrees |
| `uv` (tool) | develop, test | required | runs the Python tools, helper scripts and the hooks |
| `python` (tool) | develop, test | required | the interpreter uv installs for the packages and scripts |
| `just` (tool) | develop, test, release | required | every command is a recipe |
| `prek` (tool) | develop | required | runs the gate hooks (.pre-commit-config.yaml) |
| `gh` (tool) | develop, release | required | pull requests, issues and the template clones |
| `node` (tool) | develop, test | required | the TypeScript package's type check and tests (and the markdownlint hook) |
| `pnpm` (tool) | develop, test | required | installs the TypeScript package's dev dependencies from the lockfile |
| `cargo` (tool) | develop, test, release | required | builds and tests the crate (rustup takes the toolchain from rust-toolchain.toml) |
| `docker` (tool) | develop, test (db-tests) | optional | the store crate's tests start a throwaway Postgres (scripts/quality/with-postgres.sh) |
| `ROUTES_TEST_DATABASE_URL` (env) | develop, test (db-tests) | optional | reuse a running Postgres (a CI service container or a dev server) for the store crate's tests |
| `index.crates.io,static.crates.io,registry.npmjs.org` (network) | develop, test, release | required | dev-dependencies of the crate and the TypeScript package are fetched on first use |
| `claude` (tool) | develop | optional | Claude Code is the agent that works in this repo |
| `pypi.org,files.pythonhosted.org,github.com` (network) | develop, test, release | required | uv sync and the hook repos are fetched on first use; later runs work offline |
<!-- needs:end -->

The public API is the exported items, the cargo features and the config keys. `just q-semver` checks it against the
last tag with `cargo-semver-checks`; `just release` runs it too. Tags are never moved or deleted.
