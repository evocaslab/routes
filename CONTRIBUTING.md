# Contributing to routes

Open an issue or a pull request. The rules for changes are in [AGENTS.md](AGENTS.md); `just q-check` must pass. A
change to how links are built or matched needs the same behaviour and tests in Rust and in `ts/` (the shared cases are
in `fixtures/`).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, is dual licensed `MIT OR Apache-2.0` (documentation: CC BY 4.0), without any
additional terms or conditions.

Every commit of an outside contribution carries a `Signed-off-by` line (`git commit --signoff`): with it you certify
the [Developer Certificate of Origin 1.1](https://developercertificate.org/). There is no contributor agreement.

## Publishing to the registries

`.github/workflows/release.yml` runs on a version tag. Its publish jobs do nothing until the repository variable
`PUBLISH_CRATES` (crates.io, environment `crates-io`) or `PUBLISH_NPM` (npm with provenance, environment `npm`) is
`true`. A first release needs the environment secret `CARGO_REGISTRY_TOKEN` or `NPM_TOKEN`; after it, set up trusted
publishing and delete the secret.
