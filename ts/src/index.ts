/**
 * Named routes for web apps: the TypeScript twin of the `routes` Rust crate.
 *
 * An app declares its routes once in a table and asks for a URL by name. `{param}` is one encoded segment,
 * `{*rest}` a tail that keeps its `/`. A wrong name or parameter set throws a `RouteError` (a missing or
 * misspelt parameter is a bug the caller should see, not a link that quietly points nowhere).
 */

export type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS";

/** One named route: a method and a path template from the app root. */
export interface Route {
  readonly name: string;
  readonly method: Method;
  /** For example `/api/v1/items/{id}`; `{*rest}` takes a tail that may hold `/`. */
  readonly path: string;
}

/** The values for the placeholders of a route. Numbers are written in decimal. */
export type Params = Readonly<Record<string, string | number>>;

export type RouteErrorKind =
  | "unknown-route"
  | "missing-param"
  | "unused-param"
  | "bad-template"
  | "bad-base"
  | "dot-segment";

/** Why a path or link could not be built. */
export class RouteError extends Error {
  readonly kind: RouteErrorKind;

  constructor(kind: RouteErrorKind, detail: string) {
    super(`${kind}: ${detail}`);
    this.name = "RouteError";
    this.kind = kind;
  }
}

/** Percent-encode like the Rust crate: only `A-Z a-z 0-9 - . _ ~` stay (and `/` in a `{*rest}` tail). */
function encode(value: string, keepSlash: boolean): string {
  const text = encodeURIComponent(value).replace(/[!'()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);
  return keepSlash ? text.replace(/%2F/g, "/") : text;
}

/** Build a path from one template, encoding each value. A `.` or `..` segment in the result is refused. */
export function buildPath(template: string, params: Params = {}): string {
  const used = new Set<string>();
  const out = template.replace(/\{(\*?)([^{}]*)\}/g, (_all, star: string, name: string) => {
    if (name === "") throw new RouteError("bad-template", template);
    const value = Object.hasOwn(params, name) ? params[name] : undefined;
    if (value === undefined) throw new RouteError("missing-param", name);
    used.add(name);
    return encode(String(value), star === "*");
  });
  if (/[{}]/.test(out.replace(/%7B|%7D/gi, ""))) throw new RouteError("bad-template", template);
  const extra = Object.keys(params).find((key) => !used.has(key));
  if (extra !== undefined) throw new RouteError("unused-param", extra);
  // Checked on the result, so a segment put together from a value and the template text counts too.
  if (out.split("/").some((segment) => segment === "." || segment === "..")) {
    throw new RouteError("dot-segment", template);
  }
  return out;
}

/** Where the app is mounted: an optional public origin and a path prefix, applied in one place. */
export class Base {
  private constructor(
    readonly origin: string,
    readonly prefix: string,
  ) {}

  /** No origin, no prefix. */
  static readonly root = new Base("", "");

  /** Parse `/prefix`, `/`, `https://host` or `https://host/prefix`; a trailing `/` is dropped. */
  static parse(text: string): Base {
    let origin = "";
    let prefix = text;
    if (!text.startsWith("/")) {
      const match = /^https?:\/\/[^/?#\s]+/.exec(text);
      if (match === null) throw new RouteError("bad-base", text);
      origin = match[0];
      prefix = text.slice(origin.length);
    }
    if (/[?#\s]/.test(prefix) || prefix.startsWith("//")) throw new RouteError("bad-base", text);
    return new Base(origin, prefix.replace(/\/+$/, ""));
  }

  /** Put the origin and prefix in front of a path that starts with `/`. */
  join(path: string): string {
    return `${this.origin}${this.prefix}${path}`;
  }
}

/** The registry: every route of an app, looked up by name. */
export class Table {
  readonly routes: readonly Route[];
  private readonly byName: ReadonlyMap<string, Route>;

  constructor(routes: readonly Route[]) {
    this.routes = routes;
    this.byName = new Map(routes.map((route) => [route.name, route]));
  }

  get(name: string): Route | undefined {
    return this.byName.get(name);
  }

  /** The path of a named route, from the app root (no prefix, no origin). */
  path(name: string, params: Params = {}): string {
    const route = this.get(name);
    if (route === undefined) throw new RouteError("unknown-route", name);
    return buildPath(route.path, params);
  }

  /** The link of a named route: the `Base` origin and prefix, then the path. */
  href(base: Base, name: string, params: Params = {}): string {
    return base.join(this.path(name, params));
  }

  /** Names that appear more than once (a registry bug; a test asserts this is empty). */
  duplicateNames(): string[] {
    const seen = new Set<string>();
    const dup = new Set<string>();
    for (const { name } of this.routes) (seen.has(name) ? dup : seen).add(name);
    return [...dup];
  }
}

/** Create the one function an app calls: `apiUrl(name, params)`, the base URL coming from config. */
export function createApiUrl(
  table: Table,
  baseUrl: string,
): (name: string, params?: Params) => string {
  const base = Base.parse(baseUrl);
  return (name, params = {}) => table.href(base, name, params);
}
