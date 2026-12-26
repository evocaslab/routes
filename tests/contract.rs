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

fn released(lines: &[&str]) -> String {
    format!(
        "# routes snapshot v1, {} routes\n{}\n",
        lines.len(),
        lines.join("\n")
    )
}

#[test]
fn the_snapshot_is_sorted_and_has_no_change_against_itself() {
    let snapshot = ROUTES.snapshot().unwrap();
    assert_eq!(
        snapshot,
        released(&[
            "file GET /files/{kind}/{*rest} unset",
            "item_delete DELETE /items/{id} unset",
            "items GET /items unset",
        ])
    );
    assert_eq!(ROUTES.breaking_changes(&snapshot), Ok(Vec::new()));
}

#[test]
fn a_route_the_released_file_cannot_hold_is_refused() {
    const SPACE: Table = Table::new(&[routes::Route::new("a", Method::Get, "/a b")]);
    const COMMENT: Table = Table::new(&[routes::Route::new("#a", Method::Get, "/a")]);
    const EMPTY: Table = Table::new(&[routes::Route::new("", Method::Get, "/a")]);
    const PERMISSION: Table =
        Table::new(&[routes::Route::new("a", Method::Get, "/a").permission("a b")]);
    for table in [SPACE, COMMENT, EMPTY, PERMISSION] {
        assert!(matches!(table.snapshot(), Err(RouteError::BadSnapshot(_))));
    }
}

#[test]
fn closing_a_released_route_is_a_breaking_change() {
    const NOW: Table = Table::new(&[
        routes::Route::new("shut", Method::Get, "/a").permission("a.read"),
        routes::Route::new("moved", Method::Get, "/b").permission("b.write"),
        routes::Route::new("opened", Method::Get, "/c").public(),
        routes::Route::new("said", Method::Get, "/d").permission("d.read"),
    ]);
    let before = released(&[
        "shut GET /a public",
        "moved GET /b permission:b.read",
        "opened GET /c permission:c.read",
        "said GET /d unset",
    ]);
    let names: Vec<String> = NOW
        .breaking_changes(&before)
        .unwrap()
        .into_iter()
        .map(|change| change.name)
        .collect();
    assert_eq!(names, ["shut", "moved"]);
}

#[test]
fn a_removed_renamed_or_moved_route_is_a_breaking_change() {
    let before = released(&[
        "items GET /items unset",
        "item_delete POST /items/{id} unset",
        "file GET /files/{*rest} unset",
        "old GET /old unset",
    ]);
    let changes: Vec<(String, ChangeKind)> = ROUTES
        .breaking_changes(&before)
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
fn a_damaged_released_file_is_an_error() {
    for line in [
        "items",
        "items GET /items",
        "items GET items unset",
        "items  GET /items unset",
        "items GET /items nobody",
    ] {
        assert_eq!(
            ROUTES.breaking_changes(&released(&[line])),
            Err(RouteError::BadSnapshot(line.to_owned())),
            "{line}"
        );
    }
    // No header, and a file cut short.
    for text in [
        "",
        "items GET /items unset\n",
        "# routes snapshot v1, 2 routes\nitems GET /items unset\n",
    ] {
        assert!(
            matches!(
                ROUTES.breaking_changes(text),
                Err(RouteError::BadSnapshot(_))
            ),
            "{text}"
        );
    }
}

#[test]
fn only_a_marked_entry_of_the_newest_section_announces_a_change() {
    let before = released(&["old GET /old unset"]);
    for (changelog, announced) in [
        ("## [Unreleased]\n\n- Breaking: `old` is gone.\n", true),
        ("- **BREAKING**: `old`\n  is gone.\n", true),
        ("Breaking: the `old` route is removed.\n", true),
        ("2) Breaking: `old` is gone.\n", true),
        ("## [2]\n\n### Breaking changes\n\n- Removed `old`.\n", true),
        ("## [2]\n### Breaking\n`old` is gone.\n", true),
        ("## [2]\n\n### Breaking\n\n#42 removes `old`.\n", true),
        ("## [2]\n\n### Breaking\n\n#### Routes\n\n- `old`.\n", true),
        (
            "## [2]\n\n```sh\n# a comment\n```\n\n- Breaking: `old`.\n",
            true,
        ),
        (
            "# Changelog\n\n## [2]\n\n+ Breaking: `old` is gone.\n",
            true,
        ),
        ("- Non-breaking: `old` is renamed internally.\n", false),
        ("- `old` is gone; this is not breaking.\n", false),
        ("### Non-breaking\n\n- `old` is gone.\n", false),
        (
            "### Breaking\n\n- Something.\n\n### Removed\n\n- `old`.\n",
            false,
        ),
        ("1. Breaking: `x` changed.\n2. Removed `old`.\n", false),
        ("+ Breaking: `x` changed.\n+ Removed `old`.\n", false),
        (
            "# 2.0.0\n\n- Added `x`.\n\n# 1.0.0\n\n- Breaking: `old`.\n",
            false,
        ),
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
        let left = ROUTES.unannounced(&before, changelog).unwrap();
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
