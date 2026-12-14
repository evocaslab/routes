//! The table against a service and against its last release.

use routes::{ChangeKind, Http, Method, OriginError, OriginSet, PublicUrl, RouteError, Table};

const ROUTES: Table = Table::new(&[
    routes::Route::new("items", Method::Get, "/items"),
    routes::Route::new("item_delete", Method::Delete, "/items/{id}"),
    routes::Route::new("file", Method::Get, "/files/{kind}/{*rest}"),
]);

#[test]
fn a_service_that_serves_the_table_has_no_drift() {
    let served = [
        ("get", "/items"),
        ("DELETE", "/items/{id}"),
        ("GET", "/files/{kind}/{*rest}"),
    ];
    assert!(ROUTES.drift(served).is_empty());
}

#[test]
fn drift_names_both_sides() {
    let drift = ROUTES.drift([
        ("get", "/items"),
        ("get", "/items/{id}"),
        ("GET", "/files/{type}/{*rest}"),
    ]);
    assert_eq!(drift.unserved, ["item_delete", "file"]);
    assert_eq!(
        drift.undeclared,
        ["GET /items/{id}", "GET /files/{type}/{*rest}"]
    );
}

#[test]
fn every_route_gets_a_probe_path() {
    let paths: Vec<String> = ROUTES
        .probes(|_, name| {
            if name == "rest" {
                "a/b c".to_owned()
            } else {
                "1".to_owned()
            }
        })
        .unwrap()
        .into_iter()
        .map(|(_, path)| path)
        .collect();
    assert_eq!(paths, ["/items", "/items/1", "/files/1/a/b%20c"]);
    assert!(matches!(
        ROUTES.probes(|_, _| "..".to_owned()),
        Err(RouteError::DotSegment(_))
    ));
}

#[test]
fn the_snapshot_is_sorted_and_has_no_change_against_itself() {
    let snapshot = ROUTES.snapshot();
    assert_eq!(
        snapshot,
        "file GET /files/{kind}/{*rest}\nitem_delete DELETE /items/{id}\nitems GET /items\n"
    );
    assert_eq!(ROUTES.breaking_changes(&snapshot), Ok(Vec::new()));
}

#[test]
fn a_removed_renamed_or_moved_route_is_a_breaking_change() {
    let released = "# v1\n\nitems GET /items\nitem_delete POST /items/{id}\nfile GET /files/{*rest}\nold GET /old\n";
    let changes: Vec<(String, ChangeKind)> = ROUTES
        .breaking_changes(released)
        .unwrap()
        .into_iter()
        .map(|change| (change.name, change.kind))
        .collect();
    assert_eq!(
        changes,
        [
            ("item_delete".to_owned(), ChangeKind::Changed),
            ("file".to_owned(), ChangeKind::Changed),
            ("old".to_owned(), ChangeKind::Removed),
        ]
    );
}

#[test]
fn a_damaged_snapshot_line_is_an_error() {
    for line in ["items", "items GET", "items GET items"] {
        assert_eq!(
            ROUTES.breaking_changes(line),
            Err(RouteError::BadSnapshot(line.to_owned())),
            "{line}"
        );
    }
}

#[test]
fn only_an_entry_of_the_newest_section_announces_a_change() {
    let released = "old GET /old\n";
    for (changelog, announced) in [
        ("## [Unreleased]\n\n- Breaking: `old` is gone.\n", true),
        ("- `old` is gone.\n  This is a BREAKING change.\n", true),
        ("Breaking: the `old` route is removed.\n", true),
        ("## [Unreleased]\n\n- Removed `old`.\n", false),
        ("## [Unreleased]\n\n- Breaking: old is gone.\n", false),
        ("## [Unreleased]\n\n- Breaking: `older` is gone.\n", false),
        (
            "## [Unreleased]\n\n- Breaking: something else.\n- Removed `old`.\n",
            false,
        ),
        (
            "## [Unreleased]\n\n## [1.0.0]\n\n- Breaking: `old` is gone.\n",
            false,
        ),
    ] {
        let left = ROUTES.unannounced(released, changelog).unwrap();
        assert_eq!(left.is_empty(), announced, "{changelog}");
    }
}

#[test]
fn one_path_gives_every_redirect_link_once() {
    let url = |text| PublicUrl::parse(text, Http::LocalOnly).unwrap();
    let set = OriginSet::new(
        Some(url("https://example.org")),
        [url("https://example.org/"), url("http://localhost:8080")],
    );
    assert_eq!(
        set.links("/cb").unwrap(),
        ["https://example.org/cb", "http://localhost:8080/cb"]
    );
    assert_eq!(set.links("cb"), Err(OriginError::Malformed));
    assert_eq!(OriginSet::default().links("/cb"), Ok(Vec::new()));
}
