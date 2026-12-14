//! Build links from one registry: `cargo run --example links`.

use routes::{Base, Method, Route, Table};

const ROUTES: Table = Table::new(&[Route::new("item", Method::Get, "/api/v1/items/{id}")]);

fn main() -> Result<(), routes::RouteError> {
    let base = Base::parse("https://example.com/app/")?;
    println!("{}", ROUTES.href(&base, "item", &[("id", "a b")])?);
    Ok(())
}
