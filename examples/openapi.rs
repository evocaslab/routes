//! One table for the axum router and the utoipa `OpenAPI` document (`cargo run --example openapi`):
//! `routes::template!` gives the table's path to `.route(...)` and to `#[utoipa::path(path = ...)]`, which takes an
//! expression, so no path is written twice and a misspelt name does not compile. The test below is the recipe that
//! compares a table with an `openapi.json`, whatever generated it. axum and utoipa are dev-dependencies here only;
//! routes itself knows neither.

use std::collections::BTreeSet;

use axum::Router;
use axum::routing::{delete, get};
use routes::{Method, Route, Table};
use utoipa::OpenApi;

const ROUTES: Table = Table::new(&[
    Route::new("items", Method::Get, "/api/v1/items"),
    Route::new("item", Method::Get, "/api/v1/items/{id}"),
    Route::new("item_delete", Method::Delete, "/api/v1/items/{id}"),
]);

#[utoipa::path(get, path = routes::template!(ROUTES, "items"), responses((status = 200)))]
async fn items() {}

// utoipa cannot read the placeholders out of an expression, so `params(...)` lists them.
#[utoipa::path(
    get,
    path = routes::template!(ROUTES, "item"),
    params(("id" = u64, Path)),
    responses((status = 200))
)]
async fn item() {}

#[utoipa::path(
    delete,
    path = routes::template!(ROUTES, "item_delete"),
    params(("id" = u64, Path)),
    responses((status = 204))
)]
async fn item_delete() {}

#[derive(OpenApi)]
#[openapi(paths(items, item, item_delete))]
struct Api;

/// The router registers each handler by route name; axum panics on a template it does not accept.
fn router() -> Router {
    Router::new()
        .route(routes::template!(ROUTES, "items"), get(items))
        .route(routes::template!(ROUTES, "item"), get(item))
        .route(
            routes::template!(ROUTES, "item_delete"),
            delete(item_delete),
        )
}

/// `METHOD path` of every operation in an `openapi.json`.
fn documented(openapi_json: &str) -> Result<BTreeSet<String>, serde_json::Error> {
    let document: serde_json::Value = serde_json::from_str(openapi_json)?;
    let mut operations = BTreeSet::new();
    for (path, item) in document["paths"].as_object().into_iter().flatten() {
        for method in [
            "get", "post", "put", "patch", "delete", "head", "options", "trace",
        ] {
            if item.get(method).is_some() {
                operations.insert(format!("{} {path}", method.to_uppercase()));
            }
        }
    }
    Ok(operations)
}

/// `METHOD path` of every route in a table; filter here when the document covers only a part of it.
fn declared(table: &Table) -> BTreeSet<String> {
    table
        .routes()
        .iter()
        .map(|route| format!("{} {}", route.method.as_str(), route.path))
        .collect()
}

fn main() -> Result<(), serde_json::Error> {
    let _app = router();
    for operation in documented(&Api::openapi().to_json()?)? {
        println!("{operation}");
    }
    println!("{} routes in the table", declared(&ROUTES).len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_holds_exactly_the_routes_of_the_table() {
        let json = Api::openapi().to_json().unwrap();
        assert_eq!(documented(&json).unwrap(), declared(&ROUTES));
    }

    #[test]
    fn the_router_takes_the_templates() {
        let _app = router();
    }
}
