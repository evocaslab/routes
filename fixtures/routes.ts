// Generated from the Rust route table (routes::Table::to_typescript). Do not edit.
export const ROUTES = [
  { name: "health", method: "GET", path: "/-/api/v1/health" },
  { name: "item", method: "GET", path: "/-/api/v1/items/{id}" },
  { name: "member", method: "DELETE", path: "/-/api/v1/groups/{id}/members/{user_id}" },
  { name: "files", method: "GET", path: "/-/api/v1/files/{*path}" },
] as const;
