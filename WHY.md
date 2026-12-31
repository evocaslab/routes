# Why routes exists

**routes** keeps a web app's URL templates in one named table for Rust and TypeScript. It is for developers of Rust web
services—especially those paired with a TypeScript frontend—who want every path declared once, built by name with
percent-encoding and a shared mount prefix or public origin, matched back from a path, exported from Rust to TypeScript,
and checked for router drift or unannounced route changes without coupling to a web framework or an API schema stack.

## When not to use it

- **Rust-only Axum app wanting typed path structs:** use `TypedPath` in `axum-extra`, which binds each path template
  and its deserialized parameters to a struct and handler via `#[derive(TypedPath)]` and `RouterExt`.
- **Rust-only Axum app wanting runtime named-route lookup in the router:** use `axum-named-routes`, which wraps
  `axum::Router` with `NamedRouter` and injects a `Routes` map into handlers.
- **Axum or Actix backend wanting generated TypeScript API client functions and payload types:** use `gluer`, which
  generates TypeScript or JavaScript request functions, interfaces, and enums from Rust handlers at compile time.
- **REST API needing OpenAPI documentation and typed request/response bodies:** use `utoipa` to generate an OpenAPI
  specification from Rust handlers together with `openapi-typescript` and `openapi-fetch` in TypeScript.
- **Rust backend and TypeScript frontend preferring RPC procedures over REST URLs:** use `rspc`, which generates
  end-to-end typed queries, mutations, and subscriptions via Specta.
- **Laravel backend rather than Rust:** use `laravel/wayfinder` (generated TypeScript functions via Vite) or `ziggy`
  (Laravel's `route()` helper in JavaScript and TypeScript).
- **Only a few fixed URLs, or a need for a stable `1.0` API:** plain constants are enough for a few paths, and `routes`
  is `0.x` where minor versions may break the API.

## Compared with

| Tool | What it does better | What it does not do of this job |
| --- | --- | --- |
| [`axum-extra` (`TypedPath`)](https://docs.rs/axum-extra/latest/axum_extra/routing/trait.TypedPath.html) | Derives typed path structs (`#[derive(TypedPath)]`) tied to Axum handler extraction (`RouterExt`) and `Display` / `to_uri()` formatting. | Axum-only and Rust-only; no TypeScript package or export, and no shared table for drift or release checks. |
| [`axum-named-routes`](https://github.com/Atrociously/axum-named-routes) | Wraps `axum::Router` (`NamedRouter`) so nested routes are named in one place and extracted at runtime inside handlers via `Routes`. | Axum-only and Rust-only; maps names to static `PathBuf` paths at runtime with no TypeScript twin or compile-time name checks. |
| [`gluer`](https://github.com/nwrenger/gluer) | Generates TypeScript/JavaScript API client functions, interfaces, enums, and docstrings from Rust handlers at compile time. | Coupled to Axum and Actix; generates API client functions rather than a shared named-route URL builder for Rust and TypeScript. |
| [`utoipa`](https://github.com/juhaku/utoipa) + [`openapi-typescript`](https://github.com/openapi-ts/openapi-typescript) | Produces an OpenAPI specification and docs UI from Rust handlers and types request parameters, bodies, and responses in TypeScript (`openapi-fetch`). | Requires OpenAPI annotations and schema generation; TypeScript callers pass path template strings (such as `client.GET("/blogposts/{post_id}")`) rather than short route names, and it is not a Rust named-route URL builder. |
| [`rspc`](https://github.com/specta-rs/rspc) | End-to-end typed RPC procedures (queries, mutations, subscriptions) between Rust and TypeScript via Specta. | Replaces REST and page URL paths with RPC procedures, so it does not format or reverse-match arbitrary named URLs. |
| [`laravel/wayfinder`](https://github.com/laravel/wayfinder) | Generates importable, typed TypeScript functions for backend routes and controllers, updating through a Vite plugin. | PHP and Laravel only; cannot be used with a Rust backend. |
| [`ziggy`](https://github.com/tighten/ziggy) | Brings Laravel's named `route()` helper, `route().has()`, `route().current()`, and generated TypeScript definitions to the frontend. | PHP and Laravel only; cannot be used with a Rust backend. |

Checked on 2026-12-31.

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
- `axum-named-routes`: <https://github.com/Atrociously/axum-named-routes>
- `gluer`: <https://github.com/nwrenger/gluer>
- `utoipa`: <https://github.com/juhaku/utoipa>
- `openapi-typescript` and `openapi-fetch`: <https://github.com/openapi-ts/openapi-typescript> and <https://openapi-ts.dev/>
- `rspc`: <https://github.com/specta-rs/rspc>
- `laravel/wayfinder`: <https://github.com/laravel/wayfinder>
- `ziggy`: <https://github.com/tighten/ziggy>
