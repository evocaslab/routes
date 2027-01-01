//! Built-in practice tests: what every consumer gets by upgrading (the org's shared-libraries practice, rule 8).

use routes::{Base, Http, Method, Origin, OriginSet, PublicUrl, Route, RouteError, Table};

const ROUTES: Table = Table::new(&[
    Route::new("health", Method::Get, "/-/api/v1/health"),
    Route::new("item", Method::Get, "/-/api/v1/items/{id}"),
    Route::new(
        "member",
        Method::Delete,
        "/-/api/v1/groups/{id}/members/{user_id}",
    ),
    Route::new("files", Method::Get, "/-/api/v1/files/{*path}"),
]);

const DUP: Table = Table::new(&[
    Route::new("a", Method::Get, "/a"),
    Route::new("a", Method::Post, "/b"),
]);

#[test]
fn a_path_is_matched_back_to_its_route_and_never_through_dot_segments() {
    let found = ROUTES.match_path("/-/api/v1/items/a%2Fb").unwrap();
    assert_eq!((found.route.name, found.param("id")), ("item", Some("a/b")));
    for path in [
        "/-/api/v1/items/..",
        "/-/api/v1/items/%2E%2E",
        "/-/api/v1/files/a/%2e/b",
    ] {
        assert_eq!(ROUTES.match_path(path), None, "{path}");
    }
}

#[test]
fn a_path_without_parameters_is_the_template() {
    assert_eq!(
        ROUTES.path("health", &[]),
        Ok("/-/api/v1/health".to_owned())
    );
}

#[test]
fn values_are_percent_encoded_and_cannot_escape_their_segment() {
    assert_eq!(
        ROUTES.path("item", &[("id", "a/b?c#d e")]),
        Ok("/-/api/v1/items/a%2Fb%3Fc%23d%20e".to_owned())
    );
    assert_eq!(
        ROUTES.path("item", &[("id", "é")]),
        Ok("/-/api/v1/items/%C3%A9".to_owned())
    );
}

#[test]
fn a_wildcard_tail_keeps_its_slashes() {
    assert_eq!(
        ROUTES.path("files", &[("path", "a b/c.txt")]),
        Ok("/-/api/v1/files/a%20b/c.txt".to_owned())
    );
}

#[test]
fn several_parameters_fill_in_any_order() {
    assert_eq!(
        ROUTES.path("member", &[("user_id", "7"), ("id", "3")]),
        Ok("/-/api/v1/groups/3/members/7".to_owned())
    );
}

#[test]
fn wrong_input_is_an_error_not_a_panic() {
    assert_eq!(
        ROUTES.path("nope", &[]),
        Err(RouteError::UnknownRoute("nope".to_owned()))
    );
    assert_eq!(
        ROUTES.path("item", &[]),
        Err(RouteError::MissingParam("id".to_owned()))
    );
    assert_eq!(
        ROUTES.path("item", &[("id", "1"), ("idd", "2")]),
        Err(RouteError::UnusedParam("idd".to_owned()))
    );
    assert!(matches!(
        Route::new("x", Method::Get, "/a/{").build(&[]),
        Err(RouteError::BadTemplate(_))
    ));
    assert!(matches!(
        Route::new("x", Method::Get, "/a/{}").build(&[]),
        Err(RouteError::BadTemplate(_))
    ));
    assert!(matches!(
        Route::new("x", Method::Get, "/a}/{id}").build(&[("id", "1")]),
        Err(RouteError::BadTemplate(_))
    ));
}

#[test]
fn a_parameter_given_twice_is_named_as_such() {
    assert_eq!(
        ROUTES.path("item", &[("id", "1"), ("id", "2")]),
        Err(RouteError::DuplicateParam("id".to_owned()))
    );
}

#[test]
fn the_checked_macros_build_the_same_paths() {
    let id = 3_u64;
    assert_eq!(
        routes::path!(ROUTES, "member", user_id = "7", id = id),
        ROUTES.path("member", &[("user_id", "7"), ("id", "3")])
    );
    assert_eq!(
        routes::path!(ROUTES, "files", path = "a b/c.txt"),
        ROUTES.path("files", &[("path", "a b/c.txt")])
    );
    assert_eq!(
        routes::path!(ROUTES, "item", id = ".."),
        ROUTES.path("item", &[("id", "..")])
    );
    assert_eq!(routes::path!(ROUTES, "health"), ROUTES.path("health", &[]));
}

#[test]
fn a_dot_segment_is_refused() {
    let item = |id| ROUTES.path("item", &[("id", id)]);
    let files = |path| ROUTES.path("files", &[("path", path)]);
    for id in [".", ".."] {
        assert!(matches!(item(id), Err(RouteError::DotSegment(_))), "{id}");
    }
    for path in ["..", "../x", "a/../b", "a/.", "./a"] {
        assert!(
            matches!(files(path), Err(RouteError::DotSegment(_))),
            "{path}"
        );
    }
    assert!(matches!(
        Route::new("x", Method::Get, "/a/.{ext}").build(&[("ext", ".")]),
        Err(RouteError::DotSegment(_))
    ));
    // Dots inside a longer segment are ordinary characters.
    assert_eq!(item("..."), Ok("/-/api/v1/items/...".to_owned()));
    assert_eq!(
        files("a/.env/b..c"),
        Ok("/-/api/v1/files/a/.env/b..c".to_owned())
    );
}

#[test]
fn a_base_prefix_and_origin_are_joined_once() {
    let mounted = Base::parse("/app/").unwrap();
    assert_eq!(
        ROUTES.href(&mounted, "item", &[("id", "1")]).unwrap(),
        "/app/-/api/v1/items/1"
    );
    let public = Base::parse("https://x.example.com").unwrap();
    assert_eq!(
        ROUTES.href(&public, "health", &[]).unwrap(),
        "https://x.example.com/-/api/v1/health"
    );
    let both = Base::parse("https://x.example.com/app").unwrap();
    assert_eq!(
        ROUTES.href(&both, "health", &[]).unwrap(),
        "https://x.example.com/app/-/api/v1/health"
    );
    assert_eq!(
        ROUTES
            .href(&Base::parse("/").unwrap(), "health", &[])
            .unwrap(),
        "/-/api/v1/health"
    );
    assert_eq!(
        ROUTES.href(&Base::root(), "health", &[]).unwrap(),
        "/-/api/v1/health"
    );
}

#[test]
fn a_host_header_never_decides_where_a_link_points() {
    let main = PublicUrl::parse("https://example.org", Http::LocalOnly).unwrap();
    let set = OriginSet::new(Some(main), []);
    let spoofed = |name: &'static str| {
        matches!(name, "host" | "x-forwarded-host").then_some(&b"evil.test"[..])
    };
    let peer = std::net::IpAddr::from([192, 0, 2, 1]);
    let asked = Origin::of_request(peer, &[], spoofed, Http::LocalOnly);
    assert_eq!(set.for_request(asked.as_ref()), set.main());
}

#[test]
fn a_route_without_access_or_with_an_unknown_permission_is_reported() {
    const GUARDED: Table = Table::new(&[
        Route::new("a", Method::Get, "/a").public(),
        Route::new("b", Method::Get, "/b").permission("items.read"),
        Route::new("c", Method::Get, "/c").permission("typo"),
        Route::new("d", Method::Get, "/d"),
    ]);
    assert_eq!(GUARDED.without_access(&["items.read"]), ["c", "d"]);
}

#[test]
fn a_bad_base_is_refused() {
    for text in [
        "",
        "app",
        "ftp://x",
        "https://",
        "//evil.example",
        "/a?b",
        "https://x/#f",
        "/a b",
        "/app\n",
        "/a\tb",
        "https://x.example\n",
        "/a\0b",
    ] {
        assert!(
            matches!(Base::parse(text), Err(RouteError::BadBase(_))),
            "{text}"
        );
    }
}

#[test]
fn a_service_that_drifts_from_the_table_is_reported() {
    let drift = ROUTES.drift([("get", "/-/api/v1/health"), ("get", "/-/api/v1/secret")]);
    assert_eq!(drift.unserved, ["item", "member", "files"]);
    assert_eq!(drift.undeclared, ["GET /-/api/v1/secret"]);
}

#[test]
fn configured_public_addresses_and_dns_or_tunnel_entries_report_drift() {
    let main = PublicUrl::parse("https://app.example.org", Http::LocalOnly).unwrap();
    let missing = PublicUrl::parse("https://new.example.org/app", Http::LocalOnly).unwrap();
    let set = OriginSet::new(Some(main), [missing.clone()]);
    let drift = set.drift(["app.example.org", "old.example.org"]);
    assert_eq!(drift.missing, [missing]);
    assert_eq!(drift.unused, ["old.example.org"]);
}

#[test]
fn a_removed_route_is_reported_until_the_changelog_calls_it_breaking() {
    // The released table had one route more than today's.
    let snapshot = ROUTES.snapshot().unwrap();
    let (_, lines) = snapshot.split_once('\n').unwrap();
    let released = format!(
        "# routes snapshot v1, {} routes\n{lines}old GET /old public\n",
        ROUTES.routes().len() + 1
    );
    let quiet = "## [Unreleased]\n\n- Removed `old`.\n";
    let said = "## [Unreleased]\n\n- Breaking: `old` is removed.\n";
    assert_eq!(ROUTES.unannounced(&released, quiet).unwrap().len(), 1);
    assert_eq!(ROUTES.unannounced(&released, said).unwrap(), []);
}

#[test]
fn the_registry_has_no_duplicate_names() {
    assert_eq!(ROUTES.duplicate_names(), Vec::<&str>::new());
    assert_eq!(DUP.duplicate_names(), vec!["a"]);
}

#[test]
fn lookup_and_method() {
    let route = ROUTES.get("member").unwrap();
    assert_eq!(route.method.as_str(), "DELETE");
    assert!(ROUTES.get("missing").is_none());
}
