# User stories: routes

Reviewed against the code on 2026-12-14.

One entry per goal a Rust web app reaches with routes, the Given/When/Then line that confirms it, and the test
that proves it. Status: `built` (the named test exists). The TypeScript twin (`ts/tests/routes.test.ts`) pins the
same expected strings; the origin resolver is the backlog item `B-261211-origin-resolver`.

## Index

| Id | Goal | Actor | Status |
| --- | --- | --- | --- |
| US-1 | declare every route once and ask for it by name | web app | built |
| US-2 | fill path parameters safely | web app | built |
| US-3 | take a wildcard tail that keeps its slashes | web app | built |
| US-4 | get an error, never a panic, for wrong input | web app | built |
| US-5 | apply an app prefix and origin in one place | web app | built |
| US-6 | refuse a bad base URL at start | web app | built |
| US-7 | catch a duplicate route name in a test | web app | built |
| US-8 | have a wrong name or parameter refused when the code is built | web app | built |
| US-9 | declare the table once for the server and the web front end | web app | built |
| US-10 | find the route of a path, with its parameters | web app | built |
| US-11 | know when the service and the table differ | web app | built |
| US-12 | not break a released route without saying so | web app | built |

## US-1: declare every route once and ask for it by name

```yaml
schema: 1
id: US-1
actor: web app
goal: declare every route once and ask for it by name
why: so that no URL is a literal in the code
status: built
accept:
  - gwt: Given a table with one route, when I look it up by name, then I get its method and template.
    test: lookup_and_method
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-2: fill path parameters safely

```yaml
schema: 1
id: US-2
actor: web app
goal: fill path parameters safely
why: so that a value cannot change the shape of the path
status: built
accept:
  - gwt: Given a value with a slash or a space, when it fills a parameter, then it is percent-encoded and stays in its segment.
    test: values_are_percent_encoded_and_cannot_escape_their_segment
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-3: take a wildcard tail that keeps its slashes

```yaml
schema: 1
id: US-3
actor: web app
goal: take a wildcard tail that keeps its slashes
why: so that a file path or a nested resource fits one route
status: built
accept:
  - gwt: Given a {*rest} route, when I fill it with a/b, then the slash stays.
    test: a_wildcard_tail_keeps_its_slashes
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-4: get an error, never a panic, for wrong input

```yaml
schema: 1
id: US-4
actor: web app
goal: get an error, never a panic, for wrong input
why: so that a bad request path cannot crash the server
status: built
accept:
  - gwt: Given a missing, unused or unknown parameter, when I build a path, then I get a RouteError.
    test: wrong_input_is_an_error_not_a_panic
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-5: apply an app prefix and origin in one place

```yaml
schema: 1
id: US-5
actor: web app
goal: apply an app prefix and origin in one place
why: so that an app under a sub-path or behind a tunnel builds the right links
status: built
accept:
  - gwt: Given a base with a prefix and an origin, when I build a link, then both are joined once.
    test: a_base_prefix_and_origin_are_joined_once
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-6: refuse a bad base URL at start

```yaml
schema: 1
id: US-6
actor: web app
goal: refuse a bad base URL at start
why: so that a wrong configuration fails at start, not in a link
status: built
accept:
  - gwt: Given a base that is not a URL, when it is parsed, then it is an error.
    test: a_bad_base_is_refused
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-7: catch a duplicate route name in a test

```yaml
schema: 1
id: US-7
actor: web app
goal: catch a duplicate route name in a test
why: so that two routes never share a name
status: built
accept:
  - gwt: Given a table with a repeated name, when duplicate_names runs, then it lists the name.
    test: the_registry_has_no_duplicate_names
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-8: have a wrong name or parameter refused when the code is built

```yaml
schema: 1
id: US-8
actor: web app
goal: have a wrong name or parameter refused when the code is built
why: so that a broken link cannot reach a user
status: built
accept:
  - gwt: Given a const table, when code asks path! for a name or parameter the table lacks, then it does not compile.
    test: the_checked_macros_build_the_same_paths
proof:
  cmd: cargo test --all-features --locked
```

## US-9: declare the table once for the server and the web front end

```yaml
schema: 1
id: US-9
actor: web app
goal: declare the table once for the server and the web front end
why: so that the two cannot drift
status: built
accept:
  - gwt: Given a Rust table, when it is exported to TypeScript, then the committed file equals the export.
    test: the_typescript_export_is_current
proof:
  cmd: cargo test --all-features --locked --test shared
```

## US-10: find the route of a path, with its parameters

```yaml
schema: 1
id: US-10
actor: web app
goal: find the route of a path, with its parameters
why: so that a menu marks the current page and code reads a link without a second parser
status: built
accept:
  - gwt: Given a path built from the table, when it is matched, then I get the route and the decoded values.
    test: a_path_is_matched_back_to_its_route_and_never_through_dot_segments
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-11: know when the service and the table differ

```yaml
schema: 1
id: US-11
actor: web app
goal: know when the service and the table differ
why: so that a missing or undeclared route fails before it ships
status: built
accept:
  - gwt: Given a table and what a service serves, when they differ, then drift names both sides.
    test: a_service_that_drifts_from_the_table_is_reported
proof:
  cmd: cargo test --all-features --locked --test practices
```

## US-12: not break a released route without saying so

```yaml
schema: 1
id: US-12
actor: web app
goal: not break a released route without saying so
why: so that a bookmarked or configured link does not die unannounced
status: built
accept:
  - gwt: Given a released route that is gone, when the changelog does not call it breaking, then it is reported.
    test: a_removed_route_is_reported_until_the_changelog_calls_it_breaking
proof:
  cmd: cargo test --all-features --locked --test practices
```
