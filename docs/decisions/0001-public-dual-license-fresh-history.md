---
id: 0001-public-dual-license-fresh-history
status: accepted
date: 2026-12-14
reopen_when: the crate is published to crates.io or npm, or the umbrella name changes
---

# Public library, MIT OR Apache-2.0, first release from a fresh history

## Context

routes is used by several web apps. A public repository lets each of them depend on a git tag without a deploy key.
The maintainer chose the license and asked for the repository to become public.

## Drivers

- A consumer can depend on a tag without a deploy key.
- Nothing that was written while the repository was private may be published by accident.

## Considered options

| Option | Fits the drivers | Cost | Hard to undo |
| --- | --- | --- | --- |
| Public, history started again (chosen) | yes | the old history stays in a private archive | yes, once public |
| Public with the old history | no: text written for a private repository is published with it | none | yes |
| Stay private | no: every consumer needs a deploy key | a key per consumer | no |

## Decision

- The license is `MIT OR Apache-2.0`, at the user's option.
- The package is `evocaslab-routes` (the lab's prefix); the library name stays `routes`, so code writes `use routes::`.
- The public history starts with one commit: `v0.1.0` is the first release.
- The crate is not published to crates.io or npm; a consumer pins the git tag.
- 2026-12-14, maintainer: the registry names are `evocaslab-routes` and `@evocaslab/routes`, and from `v0.2.0` the
  manifests allow publishing. Publishing itself stays a manual step, not yet done.

## Consequences

A consumer adds `package = "evocaslab-routes"` to its dependency line. Anyone may use and fork the code, and a
publication cannot be taken back, so examples and test fixtures use only invented names.
