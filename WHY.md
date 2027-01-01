# Why routes exists

**routes** keeps a web app's URL templates in one named table for Rust and TypeScript. It is for developers of Rust web
services—especially those paired with a TypeScript frontend—who want every path declared once, built by name with
percent-encoding and a shared mount prefix or public origin, matched back from a path, exported from Rust to TypeScript,
and checked for router drift or unannounced route changes without coupling to a web framework or an API schema stack.

## In plain words

Web apps often repeat the same URL paths in both the Rust server and the TypeScript frontend, so changing a path in one place can silently break links or API calls in the other. **routes** acts like one shared phonebook: you declare every address once in a single table, and both the server and the web app ask for links by name instead of typing raw URL strings. The Rust table can also export the matching TypeScript module, so both sides stay in sync. Use it when you run a Rust web service with a TypeScript frontend or want checked links across your app; skip it for a small script or static page with only a couple of fixed URLs.

For example, instead of writing `"/api/v1/items/" + id` in several places, you register `"item"` once as `"/api/v1/items/{id}"` and ask for `"item"` with `id = 7` to get `"/api/v1/items/7"` in both Rust and TypeScript.

## When not to use it

- **Rust-only Axum app wanting typed path structs:** use `TypedPath` in `axum-extra`, which binds each path template
  and its deserialized parameters to a struct and handler via `#[derive(TypedPath)]` and `RouterExt`.
- **Rust-only Axum app wanting runtime named-route lookup in the router:** use `axum-named-routes`, which wraps
  `axum::Router` with `NamedRouter` and injects a `Routes` map into handlers. It supports axum 0.6 only.
- **Axum or Actix backend wanting generated TypeScript API client functions and payload types:** use `gluer`, which
  generates TypeScript or JavaScript request functions, interfaces, and enums from Rust handlers at compile time.
- **REST API needing OpenAPI documentation and typed request/response bodies:** use `utoipa` to generate an OpenAPI
  specification from Rust handlers together with `openapi-typescript` and `openapi-fetch` in TypeScript
  (`openapi-typescript` says it is in maintenance mode). That is the more usual way, and it does more: `routes` covers
  paths, methods and parameter names, not payloads.
- **Rust backend and TypeScript frontend preferring RPC procedures over REST URLs:** use `rspc`, which generates
  end-to-end typed queries, mutations, and subscriptions via Specta.
- **Laravel backend rather than Rust:** use `laravel/wayfinder` (generated TypeScript functions via Vite) or `ziggy`
  (Laravel's `route()` helper in JavaScript and TypeScript).
- **Only a few fixed URLs, or a need for a stable `1.0` API:** plain constants are enough for a few paths, and `routes`
  is `0.x` where minor versions may break the API.

## Compared with

Checked on 2026-12-31.

| Tool | What it does better | What it does not do of this job | Pick it instead when |
| --- | --- | --- | --- |
| [`axum-extra` (`TypedPath`)](https://docs.rs/axum-extra/latest/axum_extra/routing/trait.TypedPath.html) | Derives typed path structs (`#[derive(TypedPath)]`) tied to Axum handlers (`RouterExt`), checked against the captures at compile time. | Axum-only and Rust-only; no TypeScript export, and no shared table for drift or release checks. | only Rust on Axum needs the paths and each can be its own type |
| [`axum-named-routes`](https://github.com/Atrociously/axum-named-routes) | Wraps `axum::Router` (`NamedRouter`) so names are given where routes are registered and read in handlers via `Routes`. | Supports axum 0.6 only ([its manifest](https://github.com/Atrociously/axum-named-routes/blob/HEAD/Cargo.toml)); Rust-only; looks names up at runtime as static `PathBuf` paths, with no TypeScript twin. | an Axum app only looks up fixed paths by name inside handlers |
| [`gluer`](https://github.com/nwrenger/gluer) | Generates TypeScript/JavaScript API client functions, interfaces and enums from Rust handlers at compile time. | Axum and Actix only; generates API client functions rather than a shared named-route URL builder. | the frontend needs typed request functions for Axum or Actix handlers |
| [`utoipa`](https://github.com/juhaku/utoipa) + [`openapi-typescript`](https://github.com/openapi-ts/openapi-typescript) | Produces an OpenAPI description from Rust handlers and types parameters, bodies and responses in TypeScript (`openapi-fetch`). | TypeScript callers pass path strings (such as `client.GET("/blogposts/{post_id}")`) rather than route names; `openapi-typescript` says it is in maintenance mode. | payloads must be typed, or others need an OpenAPI description |
| [`rspc`](https://github.com/specta-rs/rspc) | End-to-end typed procedures (queries, mutations, subscriptions) between Rust and TypeScript via Specta. | Calls procedures instead of building named REST or page URLs. | the frontend can call procedures and does not need REST URLs |
| [`laravel/wayfinder`](https://github.com/laravel/wayfinder) | Generates typed TypeScript functions for Laravel routes and controllers, through a Vite plugin. | PHP and Laravel only. | the backend is Laravel and the frontend wants importable functions |
| [`ziggy`](https://github.com/tighten/ziggy) | Brings Laravel's `route()` helper, with `route().has()` and `route().current()`, to JavaScript. | PHP and Laravel only. | the backend is Laravel and the frontend wants `route()` by name |

## What stays out

- **HTTP routing and request dispatch:** `routes` does not depend on a web framework; pass `template!` or `path_under()`
  to your router (`axum`, `actix-web`, or another) instead.
- **Request/response body types and HTTP clients:** `routes` covers paths, methods, parameter names, and query encoding
  only; combine it with `utoipa` and `openapi-typescript` / `openapi-fetch` for schemas and payloads, and use
  `Table::drift` to check that both sides agree on operations.
- **Runtime authorization:** `Access::Public` and `Access::Permission` exist for coverage checks (`without_access`) and
  route-by-role tests; the server's own middleware enforces every permission.
- **Database migrations and storage in the core crate:** the core crate keeps no dependencies and no state;
  `routes-store` is an optional Postgres crate for public origins, and the app runs its own migrations or implements
  `OriginStore`.
- **Browser navigation and history:** `@evocaslab/routes` only builds and matches URLs; pair it with a frontend router
  for history and rendering.

## Sources

- `axum-extra` (`TypedPath`): <https://docs.rs/axum-extra/latest/axum_extra/routing/trait.TypedPath.html>
- `axum-named-routes`: <https://github.com/Atrociously/axum-named-routes> and
  <https://github.com/Atrociously/axum-named-routes/blob/HEAD/Cargo.toml>
- `gluer`: <https://github.com/nwrenger/gluer>
- `utoipa`: <https://github.com/juhaku/utoipa>
- `openapi-typescript` and `openapi-fetch`: <https://github.com/openapi-ts/openapi-typescript> and <https://openapi-ts.dev/>
- `rspc`: <https://github.com/specta-rs/rspc>
- `laravel/wayfinder`: <https://github.com/laravel/wayfinder>
- `ziggy`: <https://github.com/tighten/ziggy>
