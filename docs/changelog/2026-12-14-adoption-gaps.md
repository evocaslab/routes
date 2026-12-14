# claude/routes-adoption-gaps

## Added

- `Route::path_under` (templates for a nested router) and `Table::to_typescript_as` (a second table's constant name).

## Fixed

- TypeScript `createApiUrl(table, "")` builds paths from the root.
- README: a git dependency needs `version` next to `tag`; the TypeScript export goes in the formatter's ignore list.

## Why

Gaps found by the first three adoptions (`B-261214-routes-improvements`). Two are left as they are: a route has one
method (a name is one operation), and the TypeScript encoder stays equal to the Rust one.
