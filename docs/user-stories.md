# User stories: routes

Reviewed against the code on 2026-12-12.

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
