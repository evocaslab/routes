# claude/fill-261212-routes-contract-and-drift-checks

## What changed

- `Table::drift` and `Table::probes`: a service's contract test (no missing and no undeclared route).
- `Table::snapshot`, `breaking_changes`, `unannounced`: a removed, renamed or moved released route needs a changelog
  entry that says it is breaking.
- `OriginSet::links`: redirect URIs from the same addresses as mail links.
- The URL-literal ratchet's example config counts written-out addresses.

## Tests

`tests/contract.rs`, two tests in `tests/practices.rs`, one in `tests/test_check_url_literals.py`.

## Left out

The route table stays a Rust `const` (not a `routes.yaml`): names are checked at compile time and the crate has no
dependencies. An admin panel showing the resolved address and a DNS and tunnel drift check are separate items.
Item: `B-261212-routes-contract-and-drift-checks`.
