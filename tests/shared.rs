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

/// The recipe for an app: a golden test that keeps the web copy of the table current.
#[test]
fn the_typescript_export_is_current() {
    assert_eq!(
        ROUTES.to_typescript(),
        include_str!("../fixtures/routes.ts")
    );
}
