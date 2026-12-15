//! What Rust and TypeScript must agree on: `fixtures/cases.json` (both test suites run it) and `fixtures/routes.ts`
//! (the table as Rust exports it, which the TypeScript tests load and type-check).

use routes::{Base, Method, Route, RouteError, Table, with_query};
use serde_json::Value;

const CASES: &str = include_str!("../fixtures/cases.json");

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

fn cases() -> Value {
    serde_json::from_str(CASES).unwrap()
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().unwrap()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn pairs(value: &Value) -> Vec<(&str, &str)> {
    list(value, "params")
        .iter()
        .map(|pair| (text(&pair[0]), text(&pair[1])))
        .collect()
}

/// The template of a fixture route, as a `Route` to build (the fixture also holds malformed ones).
fn route(cases: &Value, name: &str) -> Option<Route> {
    let found = list(cases, "routes")
        .iter()
        .find(|route| text(&route["name"]) == name)?;
    let path: &'static str = text(&found["path"]).to_owned().leak();
    Some(Route::new("case", Method::Get, path))
}

fn kind(error: &RouteError) -> &'static str {
    match error {
        RouteError::MissingParam(_) => "missing-param",
        RouteError::UnusedParam(_) => "unused-param",
        RouteError::BadTemplate(_) => "bad-template",
        RouteError::DotSegment(_) => "dot-segment",
        _ => "other",
    }
}

#[test]
fn paths_are_built_as_the_fixture_says() {
    let cases = cases();
    for case in list(&cases, "paths") {
        let route = route(&cases, text(&case["route"])).unwrap();
        assert_eq!(
            route.build(&pairs(case)).as_deref(),
            Ok(text(&case["path"])),
            "{case}"
        );
    }
}

#[test]
fn errors_are_the_ones_the_fixture_says() {
    let cases = cases();
    for case in list(&cases, "errors") {
        let got = route(&cases, text(&case["route"])).map_or("unknown-route", |route| {
            route
                .build(&pairs(case))
                .map_or_else(|e| kind(&e), |_| "no error")
        });
        assert_eq!(got, text(&case["kind"]), "{case}");
    }
}

#[test]
fn queries_and_bases_are_as_the_fixture_says() {
    let cases = cases();
    for case in list(&cases, "queries") {
        let got = with_query(text(&case["url"]), &pairs(case));
        assert_eq!(got, text(&case["result"]), "{case}");
    }
    for case in list(&cases, "bases") {
        let base = Base::parse(text(&case["base"])).unwrap();
        assert_eq!(
            routes::href!(ROUTES, &base, "health").as_deref(),
            Ok(text(&case["url"])),
            "{case}"
        );
    }
    for base in list(&cases, "badBases") {
        assert!(Base::parse(text(base)).is_err(), "{base}");
    }
}

/// The fixture's matching table (only the method `GET` matters here: matching does not look at it).
fn matching_table(matching: &Value) -> Table {
    let routes: Vec<Route> = list(matching, "routes")
        .iter()
        .map(|route| {
            let name: &'static str = text(&route["name"]).to_owned().leak();
            let path: &'static str = text(&route["path"]).to_owned().leak();
            Route::new(name, Method::Get, path)
        })
        .collect();
    Table::new(routes.leak())
}

#[test]
fn paths_are_matched_as_the_fixture_says() {
    let cases = cases();
    let matching = &cases["matching"];
    let table = matching_table(matching);
    for case in list(matching, "paths") {
        let got = table.match_path(text(&case["path"]));
        assert_eq!(
            got.as_ref().map(|matched| matched.route.name),
            case["route"].as_str(),
            "{case}"
        );
        let params: serde_json::Map<String, Value> = got
            .iter()
            .flat_map(|matched| &matched.params)
            .map(|(name, value)| ((*name).to_owned(), Value::from(value.as_str())))
            .collect();
        assert_eq!(Value::from(params), case["params"], "{case}");
    }
    for case in list(matching, "current") {
        let got = table.is_current(text(&case["path"]), text(&case["route"]));
        assert_eq!(Some(got), case["current"].as_bool(), "{case}");
    }
    for case in list(matching, "strips") {
        let base = Base::parse(text(&case["base"])).unwrap();
        assert_eq!(
            base.strip(text(&case["path"])),
            case["result"].as_str(),
            "{case}"
        );
    }
}

#[test]
fn a_built_path_matches_back_to_its_route_and_values() {
    let cases = cases();
    for case in list(&cases, "paths") {
        let name = text(&case["route"]);
        let matched = ROUTES.match_path(text(&case["path"])).unwrap();
        assert_eq!(matched.route.name, name, "{case}");
        for (key, value) in pairs(case) {
            assert_eq!(matched.param(key), Some(value), "{case}");
        }
    }
}

#[test]
fn an_export_can_leave_routes_out() {
    let exported = ROUTES.to_typescript_where(|route| route.method == Method::Get);
    assert!(exported.contains("\"health\""));
    assert!(!exported.contains("\"member\""));
}

#[test]
fn an_export_says_who_may_call_a_route() {
    const GUARDED: Table = Table::new(&[
        Route::new("a", Method::Get, "/a").public(),
        Route::new("b", Method::Get, "/b").permission("items.read"),
    ]);
    let exported = GUARDED.to_typescript();
    assert!(exported.contains(r#"path: "/a", public: true },"#));
    assert!(exported.contains(r#"path: "/b", permission: "items.read" },"#));
}

#[test]
fn an_export_can_have_another_constant_name() {
    let exported = ROUTES.to_typescript_as("ADMIN_ROUTES", |_| true);
    assert!(exported.contains("\nexport const ADMIN_ROUTES = [\n"));
    assert_eq!(
        exported.replace("ADMIN_ROUTES", "ROUTES"),
        ROUTES.to_typescript()
    );
}

#[test]
fn a_template_below_a_nest_prefix_is_whole_segments() {
    let item = ROUTES.get("item").unwrap();
    for (prefix, rest) in [
        ("", Some("/-/api/v1/items/{id}")),
        ("/", Some("/-/api/v1/items/{id}")),
        ("/-/api/v1", Some("/items/{id}")),
        ("/-/api/v1/", Some("/items/{id}")),
        ("/-/api/v", None),
        ("/other", None),
    ] {
        assert_eq!(item.path_under(prefix), rest, "{prefix}");
    }
}

/// The recipe for an app: a golden test that keeps the web copy of the table current.
#[test]
fn the_typescript_export_is_current() {
    assert_eq!(
        ROUTES.to_typescript(),
        include_str!("../fixtures/routes.ts")
    );
}
