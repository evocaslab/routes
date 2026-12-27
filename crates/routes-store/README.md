# routes-store

The optional, database-backed part of [routes](https://github.com/evocaslab/routes#readme)' public addresses: the `routes_public_origin` table,
its SQL, an `OriginStore` trait and a Postgres store. The core crate stays free of a database; an app that does not
store its addresses does not depend on this crate.

## Install

This crate is not released yet: it is not on crates.io and the tag `v0.3.0` does not hold it. Until a release does,
depend on a commit of `main`, and take `routes` from the same commit, so there is one copy of its types. It needs
Rust 1.94 or newer. Replace `<commit>`:

```toml
[dependencies]
routes = { version = "0.3.0", package = "evocaslab-routes", git = "https://github.com/evocaslab/routes", rev = "<commit>" }
routes-store = { version = "0.3.0", package = "evocaslab-routes-store", git = "https://github.com/evocaslab/routes", rev = "<commit>" }
```

Then copy `sql/routes_public_origin.sql` (also `routes_store::SCHEMA_SQL`) unchanged into your own migrations
directory and apply it with your own migrator. The service owns its migration history.

## Use

```rust,ignore
use routes::{Http, PublicUrl};
use routes_store::{OriginStore, PgOriginStore};

let store = PgOriginStore::new(pool, Http::LocalOnly);
store.set_canonical("", &PublicUrl::parse("https://example.org", Http::LocalOnly)?).await?;
store.add_alias("", &PublicUrl::parse("https://alias.example.org", Http::LocalOnly)?).await?;
let set = store.origin_set("").await?; // routes::OriginSet: main, aliases, is_allowed, for_request
```

A scope is a key the app chooses (tenant, brand); `""` is the whole deployment. One canonical address per scope is a
database constraint. An app with another database implements `OriginStore` itself.

## Tests

`just q-check` runs them against a throwaway Postgres (`scripts/quality/with-postgres.sh`: Docker, or the server
binaries); set `ROUTES_TEST_DATABASE_URL` to use a server you started.
