# Contributing to routes

Open an issue or a pull request. The rules for changes are in [AGENTS.md](AGENTS.md); `just q-check` must pass. A
change to how links are built or matched needs the same behaviour and tests in Rust and in `ts/` (the shared cases are
in `fixtures/`).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, is dual licensed `MIT OR Apache-2.0` (documentation: CC BY 4.0), without any
additional terms or conditions.

Every commit of an outside contribution carries a `Signed-off-by` line (`git commit --signoff`): with it you certify
the [Developer Certificate of Origin 1.1](https://developercertificate.org/). There is no contributor agreement.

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

The public API is the exported items, the cargo features and the config keys. `just q-semver` checks it against the
last tag with `cargo-semver-checks`; `just release` runs it too. Tags are never moved or deleted.

## Publishing to the registries

`.github/workflows/release.yml` runs on a version tag. Its publish jobs do nothing until the repository variable
`PUBLISH_CRATES` (crates.io, environment `crates-io`) or `PUBLISH_NPM` (npm with provenance, environment `npm`) is
`true`. A first release needs the environment secret `CARGO_REGISTRY_TOKEN` or `NPM_TOKEN`; after it, set up trusted
publishing and delete the secret.
