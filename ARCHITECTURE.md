# Architecture

Reviewed against the code on 2026-12-16.

routes is a library with no process or network call of its own. A web app declares its URLs in one table and asks it
for paths and links by name. The same table shape exists in Rust (`src/`) and TypeScript (`ts/`); an app with both can
declare it in Rust and export it (`Table::to_typescript`). The core keeps no state; an app that wants its public
addresses stored adds the optional `routes-store` crate, which reads and writes one Postgres table.

## Context

```mermaid
flowchart LR
    accTitle: Context
    accDescr: A Rust server and a web front end each build their links with the routes library. A server that keeps its public addresses uses the optional store crate, which talks to the app's Postgres.
    server["web app server [Rust]"] -->|"paths, links [function call]"| crate["routes crate [Rust]"]
    front["web app front end [TypeScript]"] -->|"paths, links [function call]"| package["routes package [TypeScript]"]
    server -->|"stored addresses [function call]"| store["routes-store crate [Rust]"]
    store -->|"OriginSet [function call]"| crate
    store -->|"public_origin rows [SQL]"| db[("app database [PostgreSQL]")]
    classDef service fill:#D9EAF3,stroke:#0072B2,stroke-width:2px,color:#1B1F24
    classDef store fill:#E8F1D9,stroke:#009E73,stroke-width:2px,color:#1B1F24
    class server,front,crate,package,store service
    class db store
```

## Containers

Nothing here runs by itself: each package is compiled or bundled into the app that uses it.

| Package | Language | Ships as |
| --- | --- | --- |
| `evocaslab-routes` (`use routes::`) | Rust | part of the consumer's server binary |
| `evocaslab-routes-store` (`crates/routes-store/`, `use routes_store::`) | Rust | optional, part of the consumer's server binary; its table is created by the consumer's own migration |
| `@evocaslab/routes` (`ts/`) | TypeScript | part of the consumer's web bundle |

## Codemap

- `src/lib.rs`: the crate (`Route`, `Table`, `Base`, `Method`, `RouteError`, the compile-time macros and their `const`
  checks); it knows no web framework.
- `src/contract.rs`: what a service's tests ask a table (drift against what it serves, probe paths, breaking changes
  against the released table); no I/O, the test passes the text in.
- `src/origin.rs`: the public address (`PublicUrl`, `Origin`, `OriginSet`) and the origin of a request, with forwarded
  headers from trusted proxies only; the app stores the addresses.
- `crates/routes-store/`: the optional store of public addresses: `sql/routes_public_origin.sql` (the table, one
  canonical address per scope), the `OriginStore` trait and `PgOriginStore` on `anchor`; the tests need a Postgres
  (`scripts/quality/with-postgres.sh`).
- `ts/src/index.ts`: the TypeScript twin; the same encoding and the same refusals, with names and parameters typed.
- `fixtures/`: the cases both languages run, and the table as Rust exports it to TypeScript.
- `examples/openapi.rs`: how a table feeds axum and utoipa (dev-dependencies only).
- `scripts/quality/check_url_literals.py`: the URL-literal ratchet a consumer copies; the library does not use it.
- The rest of `scripts/` and `tests/*.py` is repository tooling and never reaches a consumer.

## Invariants

Checked by `scripts/boundaries.sh`:

- The core crate has no dependencies (the database lives only in `crates/routes-store`) and the TypeScript package no
  runtime dependencies or imports.

Checked by the tests:

- One canonical address per scope is a database constraint (`crates/routes-store/tests/store.rs` tries to break it).
- A built path never holds a `.` or `..` segment, and a value cannot leave its segment (except a `{*rest}` tail, which
  keeps its `/`).
- Rust and TypeScript build the same strings and refuse the same input (`fixtures/cases.json`, run by
  `tests/shared.rs` and `ts/tests/typed.test.ts`).
- A wrong name or parameter in a checked call does not build (`compile_fail` doctests in `src/lib.rs`, the
  `@ts-expect-error` lines in `ts/tests/typed.test.ts`).
