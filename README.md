# routes

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/generated/wordmark-dark.svg">
  <img alt="routes logo" src="brand/generated/wordmark.svg" height="56">
</picture>

Named routes for Rust and TypeScript: every path is declared once and asked for by name.

<!-- dossier:readme-badges:start -->

[![CI](https://github.com/evocaslab/routes/actions/workflows/check.yml/badge.svg)](https://github.com/evocaslab/routes/actions/workflows/check.yml) [![Release](https://img.shields.io/github/v/tag/evocaslab/routes?sort=semver&label=release)](https://github.com/evocaslab/routes/tags) [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](https://github.com/evocaslab/routes/blob/HEAD/LICENSE) ![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue) [![Docs](https://img.shields.io/badge/docs-site-blue)](https://docs.evocaslab.com/routes/)

<!-- dossier:readme-badges:end -->

Status: beta. Releases are tagged `v0.x`, so a minor version may break the API; [CHANGELOG.md](CHANGELOG.md) marks
breaking changes with a **Migration** line.

## Install 📦

The packages are [`evocaslab-routes`](https://crates.io/crates/evocaslab-routes) (Rust, `use routes::`) and
[`@evocaslab/routes`](https://www.npmjs.com/package/@evocaslab/routes) (TypeScript):

```toml
[dependencies]
routes = { package = "evocaslab-routes", version = "0.3" }
```

```bash
pnpm add @evocaslab/routes
```

## Use 🚀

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

## Docs 📚

- [Guide](docs/guide.md): matching, access, public addresses, compile-time checks, TypeScript, upgrading.
- [Docs site](https://docs.evocaslab.com/routes/): the project's pages on the web.
- [Why routes exists](WHY.md): the idea in plain words, what to use instead, what stays out.
- [Architecture](ARCHITECTURE.md): how it is built.
- [Decision records](docs/decisions/README.md): why it is so.
- [User stories](docs/user-stories.md): the goals the library serves.
- [Needs](docs/needs.md): what to install to work on it.
- [Contributing](CONTRIBUTING.md): development commands, releases and publishing.
- [All docs pages](docs/README.md): chores, runbook, incidents, changelog, agent notes.
- [Brand](BRAND.md): the name and voice.

## Use with AI agents 🤖

One agent skill, [skills/routes/SKILL.md](skills/routes/SKILL.md): how to declare routes and build links. It runs no
scripts and fetches nothing; copy `skills/routes` into your agent's skills directory (for Claude Code,
`.claude/skills/`). This repo's own rules for agents are in [AGENTS.md](AGENTS.md).

## License 📄

Code, schemas and examples: `MIT OR Apache-2.0`, at your option: [LICENSE](LICENSE). Documentation: CC BY 4.0.
The name and logo are not licensed; see [TRADEMARKS.md](TRADEMARKS.md). Which file has which licence:
[REUSE.toml](REUSE.toml). Contributions: [CONTRIBUTING.md](CONTRIBUTING.md). Report a vulnerability as
[SECURITY.md](SECURITY.md) says.
