import { describe, expect, it } from "vitest";

import { Base, RouteError, Table, buildPath, createApiUrl, originFromLocation, type Route } from "../src/index";

describe("withoutAccess", () => {
  it("names the routes with no access or an unknown permission", () => {
    const guarded = new Table([
      { name: "a", method: "GET", path: "/a", public: true },
      { name: "b", method: "GET", path: "/b", permission: "items.read" },
      { name: "c", method: "GET", path: "/c", permission: "typo" },
      { name: "d", method: "GET", path: "/d" },
    ]);
    expect(guarded.withoutAccess(["items.read"])).toEqual(["c", "d"]);
  });
});

describe("originFromLocation", () => {
  it("joins with a base path without a double slash", () => {
    const origin = originFromLocation({ protocol: "https:", host: "example.com:8443" });
    expect(Base.parse(`${origin}/app/`).join("/items")).toBe("https://example.com:8443/app/items");
  });

  it("refuses a page with no web origin", () => {
    expect(() => originFromLocation({ protocol: "file:", host: "" })).toThrow(RouteError);
  });
});

const ROUTES: readonly Route[] = [
  { name: "health", method: "GET", path: "/-/api/v1/health" },
  { name: "item", method: "GET", path: "/-/api/v1/items/{id}" },
  { name: "member", method: "DELETE", path: "/-/api/v1/groups/{id}/members/{user_id}" },
  { name: "files", method: "GET", path: "/-/api/v1/files/{*path}" },
];
const table = new Table(ROUTES);

function kindOf(run: () => unknown): string | undefined {
  try {
    run();
  } catch (error) {
    return error instanceof RouteError ? error.kind : "other";
  }
  return undefined;
}

describe("path", () => {
  it("is the template without parameters", () => {
    expect(table.path("health")).toBe("/-/api/v1/health");
  });

  it("percent-encodes values like the Rust crate", () => {
    expect(table.path("item", { id: "a/b?c#d e" })).toBe("/-/api/v1/items/a%2Fb%3Fc%23d%20e");
    expect(table.path("item", { id: "é" })).toBe("/-/api/v1/items/%C3%A9");
    expect(table.path("item", { id: "a(b)*'!" })).toBe("/-/api/v1/items/a%28b%29%2A%27%21");
    expect(table.path("item", { id: 7 })).toBe("/-/api/v1/items/7");
  });

  it("keeps the slashes of a wildcard tail", () => {
    expect(table.path("files", { path: "a b/c.txt" })).toBe("/-/api/v1/files/a%20b/c.txt");
  });

  it("fills several parameters in any order", () => {
    expect(table.path("member", { user_id: 7, id: 3 })).toBe("/-/api/v1/groups/3/members/7");
  });

  it("throws a RouteError for wrong input", () => {
    expect(kindOf(() => table.path("nope"))).toBe("unknown-route");
    expect(kindOf(() => table.path("item"))).toBe("missing-param");
    expect(kindOf(() => table.path("item", { id: 1, idd: 2 }))).toBe("unused-param");
    expect(kindOf(() => buildPath("/a/{}"))).toBe("bad-template");
    expect(kindOf(() => buildPath("/a/{"))).toBe("bad-template");
    expect(kindOf(() => table.path("item", { toString: "x" }))).toBe("missing-param");
  });
});

describe("dot segments", () => {
  it("are refused, in a value and in a wildcard tail", () => {
    for (const id of [".", ".."]) expect(kindOf(() => table.path("item", { id })), id).toBe("dot-segment");
    for (const path of ["..", "../x", "a/../b", "a/.", "./a"]) {
      expect(kindOf(() => table.path("files", { path })), path).toBe("dot-segment");
    }
    expect(kindOf(() => buildPath("/a/.{ext}", { ext: "." }))).toBe("dot-segment");
  });

  it("leaves dots inside a longer segment alone", () => {
    expect(table.path("item", { id: "..." })).toBe("/-/api/v1/items/...");
    expect(table.path("files", { path: "a/.env/b..c" })).toBe("/-/api/v1/files/a/.env/b..c");
  });
});

describe("Base", () => {
  it("joins prefix and origin once", () => {
    expect(table.href(Base.parse("/app/"), "item", { id: 1 })).toBe("/app/-/api/v1/items/1");
    expect(table.href(Base.parse("https://x.example.com"), "health")).toBe("https://x.example.com/-/api/v1/health");
    expect(table.href(Base.parse("https://x.example.com/app"), "health")).toBe(
      "https://x.example.com/app/-/api/v1/health",
    );
    expect(table.href(Base.parse("/"), "health")).toBe("/-/api/v1/health");
    expect(table.href(Base.root, "health")).toBe("/-/api/v1/health");
  });

  it("drops every trailing slash, in linear time on a long run of slashes", () => {
    expect(Base.parse("/app///").join("/items")).toBe("/app/items");
    const inner = `/a${"/".repeat(200_000)}b`;
    expect(Base.parse(inner).prefix).toBe(inner);
  }, 1000);

  it("refuses a bad base", () => {
    for (const text of [
      "",
      "app",
      "ftp://x",
      "https://",
      "//evil.example",
      "/a?b",
      "https://x/#f",
      "/a b",
      "/app\n",
      "/a\tb",
      "https://x.example\n",
      "/a\u0000b",
      "https://x.example\u0000",
      "https://x\u001f.example/app",
      "/a\u007fb",
      "/a\u0085b",
    ]) {
      expect(kindOf(() => Base.parse(text)), text).toBe("bad-base");
    }
  });
});

describe("Table and apiUrl", () => {
  it("has no duplicate names, and finds them when there are", () => {
    expect(table.duplicateNames()).toEqual([]);
    const health = { name: "health", method: "GET", path: "/h" } as const;
    expect(new Table([health, health]).duplicateNames()).toEqual(["health"]);
  });

  it("builds links from the configured base URL", () => {
    const apiUrl = createApiUrl(table, "https://example.com/app/");
    expect(apiUrl("item", { id: "x y" })).toBe("https://example.com/app/-/api/v1/items/x%20y");
    expect(apiUrl("health")).toBe("https://example.com/app/-/api/v1/health");
  });

  it("takes an empty base URL as the root", () => {
    expect(createApiUrl(table, "")("health")).toBe("/-/api/v1/health");
  });
});

describe("match", () => {
  it("never matches a malformed template with an empty or nested placeholder", () => {
    const malformed = new Table([
      { name: "empty", method: "GET", path: "/items/{}" },
      { name: "nested", method: "GET", path: "/items/{a{b}" },
    ]);
    expect(malformed.match("/items/abc")).toBeUndefined();
  });
});
