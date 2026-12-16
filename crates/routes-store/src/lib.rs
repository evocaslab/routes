//! `routes-store`: the optional, database-backed part of `routes`' public addresses.
//!
//! The core `routes` crate holds the types ([`routes::PublicUrl`], [`routes::OriginSet`]) and no database. This crate
//! adds the table those addresses are kept in ([`SCHEMA_SQL`]), the [`OriginStore`] trait and a Postgres
//! implementation, [`PgOriginStore`]. An app that keeps its addresses somewhere else implements the trait itself;
//! an app that does not store addresses does not depend on this crate and pays nothing.
//!
//! The service owns its migration history: copy [`SCHEMA_SQL`] (`sql/routes_public_origin.sql`) unchanged into its own
//! migrations directory and apply it with its own migrator (for example `anchor::migrate`).
//!
//! A *scope* is a key the app chooses (a tenant, a brand); `""` is the whole deployment. Each scope has at most one
//! canonical address (the database enforces it) and any number of aliases.

use std::future::Future;

use routes::{Http, OriginError, OriginSet, PublicUrl};
use sqlx::{PgPool, Row};

/// The `CREATE TABLE` statements of this crate, to copy into the service's migrations.
pub const SCHEMA_SQL: &str = include_str!("../sql/routes_public_origin.sql");

/// Why a store call failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The database refused or could not be reached.
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    /// A stored address no longer parses under the store's scheme rule (for example after `Http::Any` became
    /// `Http::LocalOnly`). The text is not repeated: it may carry a secret.
    #[error("a stored address is not valid: {0}")]
    Stored(OriginError),
}

/// Whether an address is the main one of its scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The main address; one per scope.
    Canonical,
    /// Another address that reaches the same app.
    Alias,
}

/// The result of the last check of an address.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// No check ran yet.
    Unchecked,
    /// The last check passed.
    Ok,
    /// The last check failed.
    Failing,
}

/// A stored address with its kind and check state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredOrigin {
    /// The address.
    pub url: PublicUrl,
    /// Canonical or alias.
    pub kind: Kind,
    /// The last check's result.
    pub status: Status,
    /// When the last check ran, in seconds since the Unix epoch; `None` before the first one.
    pub checked_at: Option<i64>,
}

/// Storage of public addresses by scope. [`PgOriginStore`] is the Postgres one.
pub trait OriginStore: Sync {
    /// Every address of `scope`, the canonical one first.
    fn list(
        &self,
        scope: &str,
    ) -> impl Future<Output = Result<Vec<StoredOrigin>, StoreError>> + Send;

    /// Make `url` the canonical address of `scope`; a previous canonical one becomes an alias.
    fn set_canonical(
        &self,
        scope: &str,
        url: &PublicUrl,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Add `url` as an alias of `scope`. An address already stored keeps its kind.
    fn add_alias(
        &self,
        scope: &str,
        url: &PublicUrl,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// Remove `url` from `scope`; `true` when it was stored. Removing the canonical address leaves the scope with
    /// none: the caller picks another with [`OriginStore::set_canonical`].
    fn remove(
        &self,
        scope: &str,
        url: &PublicUrl,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// Record the result of a check of `url` now; `true` when the address is stored.
    fn record_check(
        &self,
        scope: &str,
        url: &PublicUrl,
        passed: bool,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// The addresses of `scope` as the core crate's [`OriginSet`]: the canonical one is the main address.
    fn origin_set(
        &self,
        scope: &str,
    ) -> impl Future<Output = Result<OriginSet, StoreError>> + Send {
        async move {
            let mut main = None;
            let mut aliases = Vec::new();
            for stored in self.list(scope).await? {
                match stored.kind {
                    Kind::Canonical => main = Some(stored.url),
                    Kind::Alias => aliases.push(stored.url),
                }
            }
            Ok(OriginSet::new(main, aliases))
        }
    }
}

/// [`OriginStore`] on Postgres, in the table of [`SCHEMA_SQL`].
#[derive(Clone, Debug)]
pub struct PgOriginStore {
    pool: PgPool,
    http: Http,
}

impl PgOriginStore {
    /// A store on `pool`. `http` is the rule stored addresses are parsed with when read: the one the app used when it
    /// accepted them.
    #[must_use]
    pub const fn new(pool: PgPool, http: Http) -> Self {
        Self { pool, http }
    }
}

impl OriginStore for PgOriginStore {
    async fn list(&self, scope: &str) -> Result<Vec<StoredOrigin>, StoreError> {
        let rows = sqlx::query(
            "SELECT url, kind, status, EXTRACT(EPOCH FROM checked_at)::bigint AS checked_at \
             FROM routes_public_origin WHERE scope = $1 ORDER BY (kind = 'canonical') DESC, id",
        )
        .bind(scope)
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                let url: String = row.try_get("url")?;
                let kind: String = row.try_get("kind")?;
                let status: String = row.try_get("status")?;
                Ok(StoredOrigin {
                    url: PublicUrl::parse(&url, self.http).map_err(StoreError::Stored)?,
                    kind: if kind == "canonical" {
                        Kind::Canonical
                    } else {
                        Kind::Alias
                    },
                    status: match status.as_str() {
                        "ok" => Status::Ok,
                        "failing" => Status::Failing,
                        _ => Status::Unchecked,
                    },
                    checked_at: row.try_get("checked_at")?,
                })
            })
            .collect()
    }

    async fn set_canonical(&self, scope: &str, url: &PublicUrl) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE routes_public_origin SET kind = 'alias' WHERE scope = $1 AND kind = 'canonical' AND url <> $2")
            .bind(scope)
            .bind(url.as_str())
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO routes_public_origin (scope, url, kind) VALUES ($1, $2, 'canonical') \
             ON CONFLICT (scope, url) DO UPDATE SET kind = 'canonical'",
        )
        .bind(scope)
        .bind(url.as_str())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    async fn add_alias(&self, scope: &str, url: &PublicUrl) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO routes_public_origin (scope, url, kind) VALUES ($1, $2, 'alias') ON CONFLICT (scope, url) DO NOTHING")
            .bind(scope)
            .bind(url.as_str())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn remove(&self, scope: &str, url: &PublicUrl) -> Result<bool, StoreError> {
        let done = sqlx::query("DELETE FROM routes_public_origin WHERE scope = $1 AND url = $2")
            .bind(scope)
            .bind(url.as_str())
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }

    async fn record_check(
        &self,
        scope: &str,
        url: &PublicUrl,
        passed: bool,
    ) -> Result<bool, StoreError> {
        let done = sqlx::query("UPDATE routes_public_origin SET status = $3, checked_at = now() WHERE scope = $1 AND url = $2")
            .bind(scope)
            .bind(url.as_str())
            .bind(if passed { "ok" } else { "failing" })
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
