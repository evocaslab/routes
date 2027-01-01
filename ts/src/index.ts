/**
 * Named routes for web apps: the TypeScript twin of the `routes` Rust crate.
 *
 * An app declares its routes once in a table and asks for a URL by name. `{param}` is one encoded segment,
 * `{*rest}` a tail that keeps its `/`. A wrong name or parameter set throws a `RouteError` (a missing or
 * misspelt parameter is a bug the caller should see, not a link that quietly points nowhere).
 *
 * When the table is written inline in `new Table([...])`, or comes from a module declared `as const` (the Rust
 * crate exports one), the name and the parameters are also checked by the type checker. A table typed as
 * `readonly Route[]` (built at run time) takes any string and is checked at run time only.
 */

export type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS";

/** One named route: a method and a path template from the app root. */
export interface Route {
  readonly name: string;
  readonly method: Method;
  /** For example `/api/v1/items/{id}`; `{*rest}` takes a tail that may hold `/`. */
  readonly path: string;
  /** Open to anyone. Set `public` or `permission`; the check is `Table.withoutAccess`, the server enforces it. */
  readonly public?: true;
  /** The permission a caller needs, a name from the app's catalogue. */
  readonly permission?: string;
}

/** The values for the placeholders of a route. Numbers are written in decimal. */
export type Params = Readonly<Record<string, string | number>>;

/** The placeholder names of a template: `"/a/{id}/{*rest}"` gives `"id" | "rest"`. */
export type PathParams<P extends string> = P extends `${string}{${infer Token}}${infer Rest}`
  ? (Token extends `*${infer Name}` ? Name : Token) | PathParams<Rest>
  : never;

/** The route names of a table; `string` when the table is not known to the type checker. */
export type RouteName<R extends readonly Route[]> = R[number]["name"];

/** The template of the route with name `N`; `string` when the table is not known to the type checker. */
type PathOf<R extends readonly Route[], N extends string> = string extends RouteName<R>
  ? string
  : Extract<R[number], { readonly name: N }>["path"];

/** The arguments after the name: the parameters are required exactly when the template has placeholders. */
export type ParamArgs<P extends string> = string extends P
  ? [params?: Params]
  : [PathParams<P>] extends [never]
    ? [params?: Readonly<Record<string, never>>]
    : [params: Readonly<Record<PathParams<P>, string | number>>];

/** The function `createApiUrl` returns. */
export type ApiUrl<R extends readonly Route[]> = <N extends RouteName<R>>(
  name: N,
  ...args: ParamArgs<PathOf<R, N>>
) => string;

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
  // A brace outside a `{name}` pair: unclosed, stray or nested.
  if (/[{}]/.test(template.replace(/\{[^{}]*\}/g, ""))) throw new RouteError("bad-template", template);
  const used = new Set<string>();
  const out = template.replace(/\{(\*?)([^{}]*)\}/g, (_all, star: string, name: string) => {
    if (name === "") throw new RouteError("bad-template", template);
    const value = Object.hasOwn(params, name) ? params[name] : undefined;
    if (value === undefined) throw new RouteError("missing-param", name);
    used.add(name);
    return encode(String(value), star === "*");
  });
  const extra = Object.keys(params).find((key) => !used.has(key));
  if (extra !== undefined) throw new RouteError("unused-param", extra);
  // Checked on the result, so a segment put together from a value and the template text counts too.
  if (out.split("/").some((segment) => segment === "." || segment === "..")) {
    throw new RouteError("dot-segment", template);
  }
  return out;
}

/** Percent-decode; `undefined` for a bad escape or bytes that are not UTF-8. */
function decode(raw: string): string | undefined {
  try {
    return decodeURIComponent(raw);
  } catch {
    return undefined;
  }
}

function isDotSegment(segment: string | undefined): boolean {
  return segment === "." || segment === "..";
}

/** The first placeholder of a template, with the text before and after it. */
interface Placeholder {
  readonly literal: string;
  readonly name: string;
  readonly keepSlash: boolean;
  readonly tail: string;
}

/** Split a template at the `{` at `open`; `undefined` when it is malformed. */
function split(template: string, open: number): Placeholder | undefined {
  const literal = template.slice(0, open);
  const close = template.indexOf("}", open);
  if (close < 0 || literal.includes("}")) return undefined;
  const token = template.slice(open + 1, close);
  const keepSlash = token.startsWith("*");
  const name = keepSlash ? token.slice(1) : token;
  if (name === "" || name.includes("{")) return undefined;
  return { literal, name, keepSlash, tail: template.slice(close + 1) };
}

/** The decoded value of one placeholder; `undefined` when `path()` would not accept it. */
function captured(raw: string, keepSlash: boolean): string | undefined {
  const value = decode(raw);
  return keepSlash && value?.split("/").some(isDotSegment) ? undefined : value;
}

/** Fit `path` to `template`, adding the values to `found`. A malformed template fits nothing. */
function capture(template: string, path: string, found: Map<string, string>): boolean {
  const open = template.indexOf("{");
  if (open < 0) return !template.includes("}") && template === path;
  const placeholder = split(template, open);
  if (placeholder === undefined || !path.startsWith(placeholder.literal)) return false;
  const { literal, name, keepSlash, tail } = placeholder;
  const rest = path.slice(literal.length);
  const slash = rest.indexOf("/");
  const limit = keepSlash || slash < 0 ? rest.length : slash;
  const [nextLiteral = ""] = tail.split("{");
  // Shortest value first, backtracking when the rest of the template does not fit.
  for (let end = 1; end <= limit; end += 1) {
    const left = rest.slice(end);
    if ((tail === "" && left !== "") || !left.startsWith(nextLiteral)) continue;
    const value = captured(rest.slice(0, end), keepSlash);
    const earlier = found.get(name);
    if (value === undefined || (earlier !== undefined && earlier !== value)) continue;
    found.set(name, value);
    if (capture(tail, left, found)) return true;
    if (earlier === undefined) found.delete(name);
  }
  return false;
}

/** How specific a template is, segment by segment, as one string: a greater one wins. */
function rank(template: string): string {
  return template
    .split("/")
    .map((segment) => {
      if (segment.includes("{*")) return "0";
      if (!segment.includes("{")) return "3";
      return /^\{[^{}]*\}$/.test(segment) ? "1" : "2";
    })
    .join("");
}

/** What `match` found. Narrowing on `name` gives the parameter names of that route. */
export type Matched<R extends readonly Route[]> = string extends RouteName<R>
  ? { readonly name: string; readonly route: Route; readonly params: Readonly<Record<string, string>> }
  : {
      [N in RouteName<R>]: {
        readonly name: N;
        readonly route: Route;
        readonly params: Readonly<Record<PathParams<PathOf<R, N>>, string>>;
      };
    }[RouteName<R>];

/** Where the app is mounted: an optional public origin and a path prefix, applied in one place. */
export class Base {
  private constructor(
    readonly origin: string,
    readonly prefix: string,
  ) {}

  /** No origin, no prefix. */
  static readonly root = new Base("", "");

  /**
   * Parse `/prefix`, `/`, `https://host` or `https://host/prefix`; a trailing `/` is dropped, and a query, fragment,
   * whitespace or control character is refused.
   */
  static parse(text: string): Base {
    if (/[?#\s\p{Cc}]/u.test(text)) throw new RouteError("bad-base", text);
    let origin = "";
    let prefix = text;
    if (!text.startsWith("/")) {
      const match = /^https?:\/\/[^/]+/.exec(text);
      if (match === null) throw new RouteError("bad-base", text);
      origin = match[0];
      prefix = text.slice(origin.length);
    }
    if (prefix.startsWith("//")) throw new RouteError("bad-base", text);
    // A loop, not `/\/+$/`: that pattern takes quadratic time on a long run of `/` that does not end the string.
    let end = prefix.length;
    while (prefix[end - 1] === "/") end -= 1;
    return new Base(origin, prefix.slice(0, end));
  }

  /** Put the origin and prefix in front of a path that starts with `/`. */
  join(path: string): string {
    return `${this.origin}${this.prefix}${path}`;
  }

  /**
   * The reverse of `join`: the path from the app root, from a browser pathname or a full link. `undefined` when it is
   * outside this base.
   */
  strip(path: string): string | undefined {
    const hadOrigin = this.origin !== "" && path.startsWith(this.origin);
    const local = hadOrigin ? path.slice(this.origin.length) : path;
    if (!local.startsWith(this.prefix)) return undefined;
    const rest = local.slice(this.prefix.length);
    if (rest === "" && (hadOrigin || this.prefix !== "")) return "/";
    return rest.startsWith("/") ? rest : undefined;
  }
}

/**
 * The origin of the open page, for links the browser builds: `Base.parse(originFromLocation() + "/app/")`. It is the
 * address this user reached the app at, not necessarily the main one; the server picks that.
 */
export function originFromLocation(
  at: { readonly protocol: string; readonly host: string } = globalThis.location,
): string {
  // `file:` and a sandboxed frame have no origin to link to.
  if ((at.protocol !== "http:" && at.protocol !== "https:") || at.host === "") {
    throw new RouteError("bad-base", at.protocol);
  }
  return `${at.protocol}//${at.host}`;
}

/**
 * Append a query string to a path or link, percent-encoded like a path value. No parameters, no change. The URL
 * must not have a `#` fragment.
 */
export function withQuery(url: string, params: Params): string {
  const query = Object.entries(params)
    .map(([key, value]) => `${encode(key, false)}=${encode(String(value), false)}`)
    .join("&");
  if (query === "") return url;
  return `${url}${url.includes("?") ? "&" : "?"}${query}`;
}

/** The registry: every route of an app, looked up by name. */
export class Table<const R extends readonly Route[] = readonly Route[]> {
  readonly routes: R;
  private readonly byName: ReadonlyMap<string, Route>;

  constructor(routes: R) {
    this.routes = routes;
    this.byName = new Map(routes.map((route) => [route.name, route]));
  }

  get(name: string): Route | undefined {
    return this.byName.get(name);
  }

  /** The routes that are neither public nor guarded by a permission of `catalogue` (a test expects none). */
  withoutAccess(catalogue: readonly string[]): string[] {
    return this.routes
      .filter((route) => !route.public && (route.permission === undefined || !catalogue.includes(route.permission)))
      .map((route) => route.name);
  }

  /** The path of a named route, from the app root (no prefix, no origin). */
  path<N extends RouteName<R>>(name: N, ...[params]: ParamArgs<PathOf<R, N>>): string {
    const route = this.get(name);
    if (route === undefined) throw new RouteError("unknown-route", name);
    return buildPath(route.path, params);
  }

  /** The link of a named route: the `Base` origin and prefix, then the path. */
  href<N extends RouteName<R>>(base: Base, name: N, ...args: ParamArgs<PathOf<R, N>>): string {
    return base.join(this.path(name, ...args));
  }

  /**
   * The route whose template fits a path from the app root, with its decoded parameters. A query or fragment is
   * ignored; a mount prefix is not (remove it with `Base.strip`). The method is not looked at. The rules, the same
   * as in the Rust crate:
   *
   * - `{param}` takes a non-empty part of one segment, `{*rest}` a non-empty tail; values are percent-decoded.
   * - Template text is compared as written, a trailing `/` included.
   * - No match for a `.` or `..` segment (also written `%2E`), a bad `%` escape or a value that is not UTF-8.
   * - When several templates fit, they are compared segment by segment from the left: fixed text beats text mixed
   *   with a placeholder, which beats `{param}`, which beats `{*rest}`. Equal ones: the first declared wins.
   */
  match(path: string): Matched<R> | undefined;
  match(path: string) {
    const [local = ""] = path.split(/[?#]/, 1);
    const bad = local.split("/").some((segment) => {
      const text = decode(segment);
      return text === undefined || isDotSegment(text);
    });
    if (bad) return undefined;
    let best: { rank: string; route: Route; params: Map<string, string> } | undefined;
    for (const route of this.routes) {
      const params = new Map<string, string>();
      if (!capture(route.path, local, params)) continue;
      const score = rank(route.path);
      if (best === undefined || score > best.rank) best = { rank: score, route, params };
    }
    if (best === undefined) return undefined;
    return { name: best.route.name, route: best.route, params: Object.fromEntries(best.params) };
  }

  /** Whether `path` is the page of the route `name` (for marking the current link): the match has its template. */
  isCurrent(path: string, name: RouteName<R>): boolean {
    const found: { readonly route: Route } | undefined = this.match(path);
    return found !== undefined && found.route.path === this.get(name)?.path;
  }

  /** Names that appear more than once (a registry bug; a test asserts this is empty). */
  duplicateNames(): string[] {
    const seen = new Set<string>();
    const dup = new Set<string>();
    for (const { name } of this.routes) (seen.has(name) ? dup : seen).add(name);
    return [...dup];
  }
}

/** Create the one function an app calls: `apiUrl(name, params)`, the base URL from config (empty: the root). */
export function createApiUrl<const R extends readonly Route[]>(table: Table<R>, baseUrl: string): ApiUrl<R> {
  const base = Base.parse(baseUrl === "" ? "/" : baseUrl);
  return (name, ...args) => table.href(base, name, ...args);
}
