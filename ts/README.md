# @evocaslab/routes

Named routes for web apps: every path declared once, asked for by name, with percent-encoded values and the app prefix
applied in one place. The TypeScript twin of the Rust crate `evocaslab-routes`; both live in
[evocaslab/routes](https://github.com/evocaslab/routes).

```ts
import { Table, createApiUrl } from "@evocaslab/routes";

const table = new Table([{ name: "item", method: "GET", path: "/api/v1/items/{id}" }]);
const apiUrl = createApiUrl(table, import.meta.env.BASE_URL); // "/app/" or "https://host/app"
apiUrl("item", { id: "a b" }); // "/app/api/v1/items/a%20b"
apiUrl("itme", { id: 1 }); // type error: "itme" is not a route name

// From a path back to the route; `name` narrows the type of `params`.
table.match("/api/v1/items/a%20b"); // { name: "item", params: { id: "a b" }, route }
table.isCurrent(location.pathname, "item"); // with a prefix: Base.parse("/app/").strip(location.pathname)
```

The package ships TypeScript source and has no dependencies: use it with a bundler (Vite, esbuild) or a runtime that
loads TypeScript from `node_modules`.

Install, the full API and the upgrade notes:
[README](https://github.com/evocaslab/routes/blob/main/README.md),
[CHANGELOG](https://github.com/evocaslab/routes/blob/main/CHANGELOG.md).

License: code `MIT OR Apache-2.0`, at your option; documentation CC BY 4.0. The name and logo are not licensed
([TRADEMARKS.md](https://github.com/evocaslab/routes/blob/main/TRADEMARKS.md)).
