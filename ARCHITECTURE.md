# Architecture

Reviewed against the code on 2026-12-14.

routes is a library with no process, store or network call of its own. A web app declares its URLs in one table and
asks it for paths and links by name. The same table shape exists in Rust (`src/`) and TypeScript (`ts/`).

## Context

```mermaid
flowchart LR
    accTitle: Context
    accDescr: A Rust server and a web front end each build their links with the routes library.
    server["web app server [Rust]"] -->|"paths, links [function call]"| crate["routes crate [Rust]"]
    front["web app front end [TypeScript]"] -->|"paths, links [function call]"| package["routes package [TypeScript]"]
    classDef service fill:#D9EAF3,stroke:#0072B2,stroke-width:2px,color:#1B1F24
    class server,front,crate,package service
```

## Containers

Nothing here runs by itself: each package is compiled or bundled into the app that uses it.

| Package | Language | Ships as |
| --- | --- | --- |
| `evocaslab-routes` (`use routes::`) | Rust | part of the consumer's server binary |
| `@evocaslab/routes` (`ts/`) | TypeScript | part of the consumer's web bundle |

## Codemap

- `src/lib.rs`: the crate (`Route`, `Table`, `Base`, `Method`, `RouteError`); it knows no web framework.
- `ts/src/index.ts`: the TypeScript twin; the same encoding and the same refusals.
- `scripts/quality/check_url_literals.py`: the URL-literal ratchet a consumer copies; the library does not use it.
- The rest of `scripts/` and `tests/*.py` is repository tooling and never reaches a consumer.

## Invariants

Checked by `scripts/boundaries.sh`:

- The crate has no dependencies and the TypeScript package no runtime dependencies or imports.

Checked by the tests:

- A built path never holds a `.` or `..` segment, and a value cannot leave its segment (except a `{*rest}` tail, which
  keeps its `/`).
- Rust and TypeScript build the same strings (`tests/practices.rs`, `ts/tests/routes.test.ts`).
