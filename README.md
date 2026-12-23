# routes

Named routes for Rust and TypeScript: every path is declared once and asked for by name. Docs:
<https://docs.evocaslab.com/routes/>.

Status: beta. Releases are tagged `v0.x`, so a minor version may break the API; [CHANGELOG.md](CHANGELOG.md) marks
breaking changes with a **Migration** line. How it is built: [ARCHITECTURE.md](ARCHITECTURE.md). Why it is so:
[decision records](docs/decisions/).

## Install

The packages are [`evocaslab-routes`](https://crates.io/crates/evocaslab-routes) (Rust, `use routes::`) and
[`@evocaslab/routes`](https://www.npmjs.com/package/@evocaslab/routes) (TypeScript):

```toml
[dependencies]
routes = { package = "evocaslab-routes", version = "0.2" }
```

```bash
pnpm add @evocaslab/routes
```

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

assert_eq!(ROUTES.path("item", &[("id", "a b")])?, "/api/v1/items/a%20b");
// An app under /app/ or behind a tunnel: the prefix and origin are applied in one place.
let base = Base::parse("https://example.com/app/")?;
assert_eq!(ROUTES.href(&base, "item", &[("id", "1")])?, "https://example.com/app/api/v1/items/1");
# Ok::<(), routes::RouteError>(())
```

`{*rest}` takes a tail that keeps its `/`. Every value is percent-encoded; a missing, unused, repeated or unknown name
is a `RouteError`, never a panic, and so is a path that would hold a `.` or `..` segment. `Table::routes()` lists the
table; `duplicate_names()` is for a test. `routes::with_query(&url, &[("next", "/a?b=1")])` appends an encoded query.

More in [examples/](https://github.com/evocaslab/routes/tree/main/examples) (`cargo run --example links`) and `cargo doc --open`.

### From a path back to the route

```rust
let found = ROUTES.match_path("/api/v1/items/a%20b?tab=1").unwrap(); // Option<Matched>
assert_eq!((found.route.name, found.param("id")), ("item", Some("a b")));
ROUTES.is_current(pathname, "item");        // mark the current menu link
base.strip("/app/api/v1/items/1");          // Some("/api/v1/items/1"): take the prefix off first
```

`{param}` takes a non-empty part of one segment, `{*rest}` a non-empty tail, both percent-decoded; a `.` or `..`
segment (also `%2E`), a bad escape or non-UTF-8 never matches. When several templates fit, the most specific wins,
segment by segment from the left: fixed text, then text mixed with a placeholder, then `{param}`, then `{*rest}`;
equal ones keep the declaration order. The method is not looked at. TypeScript has the same: `table.match(path)` (the
`name` narrows the `params` type), `table.isCurrent(path, name)` and `base.strip(path)`.

### Who may call a route

Say it on the route, and test that no route is left out; a route-by-role test reads the same field.

```rust
Route::new("health", Method::Get, "/health").public(),
Route::new("items", Method::Get, "/items").permission("items.read"),

assert!(ROUTES.without_access(&CATALOGUE).is_empty());   // TypeScript: table.withoutAccess(catalogue)
```

This protects nothing by itself: the server enforces each permission. The TypeScript export carries the field; leave
routes the browser should not list out with `to_typescript_where`.

### The public address

Links made with no request (invites, mail, jobs) need a configured address, because behind a proxy the `Host` header
says nothing reliable.

```rust
use routes::{Http, Origin, OriginSet, PublicUrl};

// `https` only, or plain `http` for this machine; `Http::Any` for a LAN app without TLS.
let main = PublicUrl::parse("https://example.org/app/", Http::LocalOnly)?;
let set = OriginSet::new(Some(main), []);                  // the main address and its aliases
let link = routes::href!(ROUTES, &set.main().unwrap().base(), "item", id = 7)?;

// For a request: forwarded headers count only from a trusted proxy, and only a configured address is picked.
let headers = |name| request.headers().get_all(name).iter().map(HeaderValue::as_bytes);
let asked = Origin::of_request(peer, &trusted_proxies, headers, Http::LocalOnly);
let url = set.for_request(asked.as_ref());
set.is_allowed("https://example.org");                     // an `Origin` header
```

Build one `OriginSet` per scope (the whole app, or one tenant) from what the app stored, and add the deployment's own
setting with `with_fallback`. This crate stores nothing; to keep the addresses in Postgres, add the optional
[`routes-store`](crates/routes-store/README.md) crate (a table, its SQL and a store), or implement your own storage.
Host names are ASCII: an international one is written in its `xn--` form, as browsers send it. In the browser,
`originFromLocation()` (TypeScript) gives the page's origin for `Base.parse(originFromLocation() + "/app/")`.

### Checked at compile time

For a `const` table and a name written in the code, the macros check the name and the parameters when the code is
compiled (`cargo check` is enough). The methods above stay for names known only at run time.

```rust
let path = routes::path!(ROUTES, "item", id = user_id)?;          // Result<String, RouteError>
let link = routes::href!(ROUTES, &base, "item", id = user_id)?;   // the same, with the base
const ITEM: &str = routes::template!(ROUTES, "item");             // "/api/v1/items/{id}"
```

```text
error[E0080]: evaluation panicked: routes: unknown route name
  |
  |     let _ = routes::path!(ROUTES, "itme", id = 1);
```

The other messages are `a path parameter is missing`, `the route has no such path parameter`,
`a path parameter is given more than once` and `bad path template`. A value can still be refused at run time (a `.` or
`..` segment), so `path!` returns a `Result`.

### Routers and `OpenAPI`

Templates are [axum](https://docs.rs/axum) 0.8 path syntax, and `template!` is an expression, so the table stays the
only place a path is written:

```rust
let app = Router::new().route(routes::template!(ROUTES, "item"), get(item));

#[utoipa::path(get, path = routes::template!(ROUTES, "item"), params(("id" = u64, Path)), responses((status = 200)))]
async fn item() {}
```

For a router mounted with `nest`, `route.path_under("/api/v1")` is the template below that prefix. A route has one
method: give each operation on a path its own name, and register them on the one template.

routes has no dependency on either. With utoipa (6) an expression in `path = ...` carries no placeholder names, so
list them in `params(...)`. To check a table against an `openapi.json` from any generator, give its operations to
`Table::drift` in a test:
[examples/openapi.rs](https://github.com/evocaslab/routes/blob/main/examples/openapi.rs) has both
(`cargo test --example openapi`).

### Contract and drift tests

A service keeps three tests, so a route cannot change unnoticed:

```rust
// 1. The service serves the table and nothing else. `served` is `(method, path template)` pairs: the operations of
//    its openapi.json, or its router's own list.
assert!(ROUTES.drift(served).is_empty());

// 2. Every route answers: send each probe to the running app and fail on its "no such route" reply.
for (route, path) in ROUTES.probes(|_route, _param| "1".to_owned())? { /* request route.method and path */ }

// 3. A released route is not removed, renamed or moved without a word.
let released = include_str!("../routes.released");
assert_eq!(ROUTES.unannounced(released, include_str!("../CHANGELOG.md"))?, []);
```

`routes.released` is `ROUTES.snapshot()` written by the release step (not on every change). A removed, renamed or moved
route is a breaking change, and so is a released route that now needs a permission or another one; a new route is not.
A change is announced by one entry of the newest changelog section (the first level-2 heading) that names the released
route in backticks and starts with "Breaking", or stands under a "Breaking" heading of level three.

Redirect URIs and mail links come from the same list: `set.links("/auth/callback")` is the callback on every address of
an `OriginSet`, main first, and `set.main()` makes the link for a mail. `set.drift(entries)` compares the configured
addresses with DNS record or tunnel hostnames (`OriginDrift::missing` and `OriginDrift::unused`).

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
[fixtures/](https://github.com/evocaslab/routes/tree/main/fixtures). `just q-check` runs the TypeScript lint, type check,
tests and `pnpm audit` (needs Node and pnpm).

## URL-literal ratchet

`scripts/quality/check_url_literals.py` counts quoted path literals (`"/api/..."`, `"https://..."` when the schemes
are among the `roots`, and `` `${API}...` `` for the `prefixes` you list) outside the registry files and Rust `#[cfg(test)]` modules, and
compares each file with a committed baseline: a file above its count fails, a file below it needs `--lower`, so the
count only goes down. Copy the script into a consumer's `scripts/quality/`, copy
[docs/url-literals.example.toml](https://github.com/evocaslab/routes/blob/main/docs/url-literals.example.toml) to `scripts/quality/url-literals.toml` (roots,
registry files and other exclusions with reasons), run `--lower` once to record the baseline, then run
`scripts/quality/check_url_literals.py --against origin/main` as a gate stage.

## Use with AI agents

The repo ships one agent skill,
[skills/routes/SKILL.md](https://github.com/evocaslab/routes/blob/main/skills/routes/SKILL.md): how an agent declares
routes and builds links with routes. It runs no scripts and fetches nothing. Copy the `skills/routes` folder into your
agent's skills directory (for Claude Code, `.claude/skills/`) to use it. This repo's own rules for agents are in
[AGENTS.md](https://github.com/evocaslab/routes/blob/main/AGENTS.md). The goals the library serves are in
[docs/user-stories.md](https://github.com/evocaslab/routes/blob/main/docs/user-stories.md); the name and voice are in
[BRAND.md](https://github.com/evocaslab/routes/blob/main/BRAND.md).

## Upgrading

1. Change the version in your `Cargo.toml` or `package.json` and update the lockfile.
2. Read [CHANGELOG.md](https://github.com/evocaslab/routes/blob/main/CHANGELOG.md) between the two versions, the **Migration** lines first.
3. Run your tests; if they fail, stay on the old version and open an issue.

A fix needed in the library is a branch here and a new patch release, never a `[patch]` in the consumer.

## License

Code, schemas and examples: `MIT OR Apache-2.0`, at your option:
[LICENSE](https://github.com/evocaslab/routes/blob/main/LICENSE). Documentation: CC BY 4.0. The name and logo are not
licensed; see [TRADEMARKS.md](https://github.com/evocaslab/routes/blob/main/TRADEMARKS.md). Which file has which
licence: [REUSE.toml](https://github.com/evocaslab/routes/blob/main/REUSE.toml). Contributions:
[CONTRIBUTING.md](https://github.com/evocaslab/routes/blob/main/CONTRIBUTING.md). Report a vulnerability as
[SECURITY.md](https://github.com/evocaslab/routes/blob/main/SECURITY.md) says.

## Develop

```bash
just setup-all   # tools, hooks (needs rustup; cargo-deny, cargo-semver-checks via `cargo install --locked`)
just q-fast      # edit loop
just q-check     # full gate: fmt, clippy -D warnings, doc, tests (a throwaway Postgres in Docker for routes-store), cargo-deny, TypeScript, script checks
just ts-check    # TypeScript only: install, ESLint, type check (`ts-test`, `ts-audit`: tests, advisories)
just release 0.3.0        # on a clean main with a green gate: tag v0.3.0 (add `push` to push it)
```

### Publishing to the registries

`.github/workflows/release.yml` runs on a version tag. Its publish jobs do nothing until the repository variable
`PUBLISH_CRATES` (crates.io, environment `crates-io`) or `PUBLISH_NPM` (npm with provenance, environment `npm`) is
`true`. A first release needs the environment secret `CARGO_REGISTRY_TOKEN` or `NPM_TOKEN`; after it, set up trusted
publishing and delete the secret.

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
| `tmux` (tool) | develop | optional | hosts the Claude Code sessions (just cc-1) |
| `claude` (tool) | develop | optional | Claude Code is the agent that works in this repo |
| `pypi.org,files.pythonhosted.org,github.com` (network) | develop, test, release | required | uv sync and the hook repos are fetched on first use; later runs work offline |
<!-- needs:end -->

The public API is the exported items, the cargo features and the config keys. `just q-semver` checks it against the
last tag with `cargo-semver-checks`; `just release` runs it too. Tags are never moved or deleted.
