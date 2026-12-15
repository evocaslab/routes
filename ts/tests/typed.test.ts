/**
 * The type checks (`pnpm typecheck` fails when an `@ts-expect-error` line starts to compile) and the fixtures the
 * Rust tests run too: `fixtures/cases.json` and `fixtures/routes.ts`, the table as Rust exports it.
 */
import { describe, expect, it } from "vitest";

import cases from "../../fixtures/cases.json";
import { ROUTES } from "../../fixtures/routes";
import { Base, RouteError, Table, createApiUrl, withQuery, type Route } from "../src/index";

const table = new Table(ROUTES);

/** Rows of `[key, value]` as an object. */
function params(rows: string[][]): Record<string, string> {
  return Object.fromEntries(rows.map(([key = "", value = ""]) => [key, value]));
}

function kindOf(run: () => unknown): string | undefined {
  try {
    run();
  } catch (error) {
    return error instanceof RouteError ? error.kind : "other";
  }
  return undefined;
}

/** The fixture table is loaded at run time: any name, no type checks. */
const loose = new Table(cases.routes.map(({ name, path }): Route => ({ name, path, method: "GET" })));

describe("shared fixtures", () => {
  it("builds the same paths as Rust", () => {
    for (const { route, params: rows, path } of cases.paths) expect(loose.path(route, params(rows))).toBe(path);
  });

  it("refuses what Rust refuses", () => {
    for (const { route, params: rows, kind } of cases.errors) {
      expect(kindOf(() => loose.path(route, params(rows))), `${route} ${kind}`).toBe(kind);
    }
  });

  it("builds the same queries and links", () => {
    for (const { url, params: rows, result } of cases.queries) expect(withQuery(url, params(rows))).toBe(result);
    for (const { base, url } of cases.bases) expect(table.href(Base.parse(base), "health")).toBe(url);
    for (const base of cases.badBases) expect(kindOf(() => Base.parse(base)), base).toBe("bad-base");
  });
});

describe("matching", () => {
  const { routes, paths, current, strips } = cases.matching;
  const matching = new Table(routes.map(({ name, path }): Route => ({ name, path, method: "GET" })));

  it("matches like Rust", () => {
    for (const { path, route, params: values } of paths) {
      const found = matching.match(path);
      expect(found?.name ?? null, path).toBe(route);
      expect(found?.params ?? {}, path).toEqual(values);
    }
    for (const { path, route, current: expected } of current) {
      expect(matching.isCurrent(path, route), `${path} ${route}`).toBe(expected);
    }
    for (const { base, path, result } of strips) {
      expect(Base.parse(base).strip(path) ?? null, `${base} ${path}`).toBe(result);
    }
  });

  it("matches a built path back to its route and values", () => {
    for (const { route, params: rows, path } of cases.paths) {
      const found = table.match(path);
      expect(found?.name, path).toBe(route);
      expect(found?.params, path).toEqual(params(rows));
    }
  });

  it("types the parameters by the matched name", () => {
    const found = table.match("/-/api/v1/groups/3/members/7");
    expect(found?.name).toBe("member");
    if (found?.name === "member") {
      const ids: string[] = [found.params.id, found.params.user_id];
      expect(ids).toEqual(["3", "7"]);
      // @ts-expect-error the route has no such parameter
      expect(found.params.idd).toBeUndefined();
    }
    // @ts-expect-error unknown route name
    expect(table.isCurrent("/-/api/v1/health", "nope")).toBe(false);
    const dynamic: Table = table;
    expect(dynamic.match("/-/api/v1/health")?.name).toBe("health");
  });
});

describe("types", () => {
  it("accepts the right names and parameters", () => {
    expect(table.path("member", { id: 3, user_id: 7 })).toBe("/-/api/v1/groups/3/members/7");
    expect(table.path("files", { path: "a/b" })).toBe("/-/api/v1/files/a/b");
    expect(table.path("health", {})).toBe("/-/api/v1/health");
    const apiUrl = createApiUrl(table, "/app/");
    expect(apiUrl("item", { id: 1 })).toBe("/app/-/api/v1/items/1");
    const inline = new Table([{ name: "a", method: "GET", path: "/a/{id}" }]);
    expect(inline.path("a", { id: 1 })).toBe("/a/1");
  });

  it("refuses the wrong ones at type check, and at run time too", () => {
    const apiUrl = createApiUrl(table, "/");
    const inline = new Table([{ name: "a", method: "GET", path: "/a/{id}" }]);
    const wrong = [
      // @ts-expect-error unknown route name
      () => table.path("itme", { id: 1 }),
      // @ts-expect-error missing parameters
      () => table.path("item"),
      // @ts-expect-error one of two parameters is missing
      () => table.path("member", { id: 1 }),
      // @ts-expect-error misspelt parameter
      () => table.path("item", { idd: 1 }),
      // @ts-expect-error extra parameter
      () => table.path("item", { id: 1, idd: 2 }),
      // @ts-expect-error the route takes no parameters
      () => table.path("health", { id: 1 }),
      // @ts-expect-error unknown name through href
      () => table.href(Base.root, "nope"),
      // @ts-expect-error missing parameter through createApiUrl
      () => apiUrl("files"),
      // @ts-expect-error a table written inline is checked too
      () => inline.path("b", { id: 1 }),
    ];
    for (const run of wrong) expect(kindOf(run), String(run)).toBeDefined();
  });

  it("lets a run-time table take any string", () => {
    const dynamic: Table = loose;
    const { name }: { name: string } = { name: "health" };
    expect(dynamic.path(name)).toBe("/-/api/v1/health");
    expect(createApiUrl(dynamic, "/")(name, {})).toBe("/-/api/v1/health");
  });
});
