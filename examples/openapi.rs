//! One table for the axum router and the utoipa `OpenAPI` document (`cargo run --example openapi`):
//! `routes::template!` gives the table's path to `.route(...)` and to `#[utoipa::path(path = ...)]`, which takes an
//! expression, so no path is written twice and a misspelt name does not compile. The test below is the recipe that
//! compares a table with an `openapi.json`, whatever generated it. axum and utoipa are dev-dependencies here only;
//! routes itself knows neither.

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

/// `(method, path)` of every operation in an `openapi.json`: what [`Table::drift`] compares a table with.
fn documented(openapi_json: &str) -> Result<Vec<(String, String)>, serde_json::Error> {
    let document: serde_json::Value = serde_json::from_str(openapi_json)?;
    let mut operations = Vec::new();
    for (path, item) in document["paths"].as_object().into_iter().flatten() {
        for method in [
            "get", "post", "put", "patch", "delete", "head", "options", "trace",
        ] {
            if item.get(method).is_some() {
                operations.push((method.to_owned(), path.clone()));
            }
        }
    }
    Ok(operations)
}

fn main() -> Result<(), serde_json::Error> {
    let _app = router();
    let operations = documented(&Api::openapi().to_json()?)?;
    let drift = ROUTES.drift(
        operations
            .iter()
            .map(|(method, path)| (method.as_str(), path.as_str())),
    );
    println!(
        "{} operations, {} routes in the table, drift: {drift:?}",
        operations.len(),
        ROUTES.routes().len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_holds_exactly_the_routes_of_the_table() {
        let operations = documented(&Api::openapi().to_json().unwrap()).unwrap();
        // Filter the table here when the document covers only a part of it.
        let drift = ROUTES.drift(
            operations
                .iter()
                .map(|(method, path)| (method.as_str(), path.as_str())),
        );
        assert!(drift.is_empty(), "{drift:?}");
    }

    #[test]
    fn the_router_takes_the_templates() {
        let _app = router();
    }
}
