//! Tests against a real PostgreSQL. They run when `ROUTES_TEST_DATABASE_URL` names a server where the role may
//! `CREATE DATABASE` (`scripts/quality/with-postgres.sh` starts a throwaway one); otherwise each prints a skip line.

use anchor::testing::{TestDb, admin_url_from_env};
use routes::{Http, PublicUrl};
use routes_store::{Kind, OriginStore, PgOriginStore, SCHEMA_SQL, Status};

const ENV: &str = "ROUTES_TEST_DATABASE_URL";

/// A migrated throwaway database and a store on it, or `None` after saying why the test does nothing.
async fn setup() -> Option<(TestDb, PgOriginStore)> {
    let Ok(admin) = admin_url_from_env(ENV) else {
        // CI must not skip silently: the gate sets the variable through with-postgres.sh.
        assert!(std::env::var_os("CI").is_none(), "{ENV} must be set in CI");
        eprintln!("SKIPPED: {ENV} is not set, the database tests did nothing");
        return None;
    };
    let db = TestDb::empty(&admin).await.unwrap();
    sqlx::raw_sql(SCHEMA_SQL).execute(&db.pool).await.unwrap();
    let store = PgOriginStore::new(db.pool.clone(), Http::LocalOnly);
    Some((db, store))
}

fn url(text: &str) -> PublicUrl {
    PublicUrl::parse(text, Http::LocalOnly).unwrap()
}

#[tokio::test]
async fn an_empty_scope_has_no_main_address() {
    let Some((db, store)) = setup().await else {
        return;
    };
    assert_eq!(store.list("").await.unwrap().len(), 0);
    assert_eq!(store.origin_set("").await.unwrap().main(), None);
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn the_canonical_address_is_the_main_one_and_aliases_follow() {
    let Some((db, store)) = setup().await else {
        return;
    };
    store
        .add_alias("", &url("https://alias.example.org/app"))
        .await
        .unwrap();
    store
        .set_canonical("", &url("https://example.org"))
        .await
        .unwrap();

    let listed = store.list("").await.unwrap();
    assert_eq!(
        listed.iter().map(|o| o.kind).collect::<Vec<_>>(),
        [Kind::Canonical, Kind::Alias]
    );
    assert_eq!(listed[0].status, Status::Unchecked);
    assert_eq!(listed[0].checked_at, None);

    let set = store.origin_set("").await.unwrap();
    assert_eq!(
        set.main().map(PublicUrl::as_str),
        Some("https://example.org")
    );
    assert!(set.is_allowed("https://alias.example.org"));
    assert!(!set.is_allowed("https://evil.test"));
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn a_new_canonical_address_demotes_the_old_one_so_each_scope_keeps_exactly_one() {
    let Some((db, store)) = setup().await else {
        return;
    };
    store
        .set_canonical("brand", &url("https://one.example.org"))
        .await
        .unwrap();
    store
        .set_canonical("brand", &url("https://two.example.org"))
        .await
        .unwrap();
    store
        .set_canonical("brand", &url("https://one.example.org"))
        .await
        .unwrap();

    let listed = store.list("brand").await.unwrap();
    let canonical: Vec<_> = listed
        .iter()
        .filter(|o| o.kind == Kind::Canonical)
        .collect();
    assert_eq!(canonical.len(), 1);
    assert_eq!(canonical[0].url.as_str(), "https://one.example.org");
    assert_eq!(listed.len(), 2);
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn the_database_refuses_a_second_canonical_address_in_a_scope() {
    let Some((db, store)) = setup().await else {
        return;
    };
    store
        .set_canonical("", &url("https://one.example.org"))
        .await
        .unwrap();
    let second = sqlx::query("INSERT INTO routes_public_origin (scope, url, kind) VALUES ('', 'https://two.example.org', 'canonical')")
        .execute(&db.pool)
        .await;
    assert!(second.is_err());
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn scopes_do_not_see_each_other() {
    let Some((db, store)) = setup().await else {
        return;
    };
    store
        .set_canonical("a", &url("https://a.example.org"))
        .await
        .unwrap();
    store
        .set_canonical("b", &url("https://b.example.org"))
        .await
        .unwrap();
    assert_eq!(store.list("a").await.unwrap().len(), 1);
    assert_eq!(
        store
            .origin_set("b")
            .await
            .unwrap()
            .main()
            .map(PublicUrl::as_str),
        Some("https://b.example.org")
    );
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn adding_an_alias_keeps_the_kind_of_an_address_already_stored() {
    let Some((db, store)) = setup().await else {
        return;
    };
    store
        .set_canonical("", &url("https://example.org"))
        .await
        .unwrap();
    store
        .add_alias("", &url("https://example.org"))
        .await
        .unwrap();
    let listed = store.list("").await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].kind, Kind::Canonical);
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn a_check_is_recorded_and_remove_reports_whether_anything_was_stored() {
    let Some((db, store)) = setup().await else {
        return;
    };
    let main = url("https://example.org");
    store.set_canonical("", &main).await.unwrap();

    assert!(store.record_check("", &main, false).await.unwrap());
    let listed = store.list("").await.unwrap();
    assert_eq!(listed[0].status, Status::Failing);
    assert!(listed[0].checked_at.is_some());
    assert!(store.record_check("", &main, true).await.unwrap());
    assert_eq!(store.list("").await.unwrap()[0].status, Status::Ok);

    assert!(
        !store
            .record_check("", &url("https://unknown.example.org"), true)
            .await
            .unwrap()
    );
    assert!(store.remove("", &main).await.unwrap());
    assert!(!store.remove("", &main).await.unwrap());
    db.cleanup().await.unwrap();
}

#[tokio::test]
async fn a_stored_address_the_scheme_rule_now_refuses_is_an_error_not_a_silent_skip() {
    let Some((db, _)) = setup().await else { return };
    let lax = PgOriginStore::new(db.pool.clone(), Http::Any);
    lax.set_canonical(
        "",
        &PublicUrl::parse("http://intranet.example.org", Http::Any).unwrap(),
    )
    .await
    .unwrap();
    let strict = PgOriginStore::new(db.pool.clone(), Http::LocalOnly);
    assert!(matches!(
        strict.list("").await,
        Err(routes_store::StoreError::Stored(_))
    ));
    db.cleanup().await.unwrap();
}
