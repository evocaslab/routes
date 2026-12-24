# chore/nightly-mutants

## What changed

A nightly GitHub-hosted workflow (`.github/workflows/mutants.yml`) runs cargo-mutants on the Rust lines changed since
the last night and goes red when a mutant survives. It is not a required check and never blocks a merge (HQ item
`B-261125-nightly-slow-test-layers`).
