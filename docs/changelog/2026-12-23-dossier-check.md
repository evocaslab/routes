# claude/fill-261223-dossier-check-routes

## Changed

- The full `dossier check` passes, and the commit hook and CI now run all of it (dossier v0.5.0), not only the user
  stories.
- The crates.io page is built from the generated `README.registry.md` (absolute links at the release tag). Run
  `dossier registry --write` after a change to `README.md` or to the version; the gate fails on a stale copy.

Closes hq backlog item `B-261223-dossier-check-routes`.
