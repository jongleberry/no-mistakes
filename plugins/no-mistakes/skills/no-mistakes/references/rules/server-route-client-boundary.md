# `server-route-client-boundary`

Keeps client/helper code out of server route folders.

```yaml
projects:
  api:
    type: server
    root: backend
    routes: ['api/**']
rules:
  - rule: server-route-client-boundary
    projects: [api]
```

Counterexample: `backend/api/users/client.ts` beside route definitions.

Fix: move clients to an allowed client/service directory and keep route folders
focused on route definitions. For an exported loader, move the request
into a service outside the route folder and call that service from the loader.

## Why and when

Use this rule for server applications where route directories are deployment
boundaries and client code would blur ownership or accidentally enter a server
bundle.

## What it catches/requires

In an established route folder, the global `fetch` or
`globalThis.fetch` counts when the leading static text of its expanded URL
starts with `http://` or `https://` (in any letter case), whatever follows.
This includes exported server-side loaders, every request method, runtime path,
query or host parts, constant origins and aliases, templates, and `+` string
concatenation. For example, all calls below cross the boundary.

```ts
const origin = 'https://example.test';
export const load = () => fetch(`${origin}/users`);
export const byId = (id: string) => fetch(`https://example.test/users/${id}`);
export const search = (page: number) => fetch(`${origin}/users?page=${page}`);
export const concat = (id: string) => fetch('https://example.test/users/' + id);
export const dynamicHost = (host: string) => fetch(`https://${host}/users`);
export const save = () => globalThis.fetch('HTTP://example.test/users', { method: 'POST' });
```

The URL restriction applies only to the global API. Relative URLs
(`fetch('/users')`, ``fetch(`/users/${id}`)``, `fetch('//example.test/users')`),
non-HTTP schemes (`fetch('data:text/plain,ok')`), and URLs whose start is not
known (`fetch(url)`, ``fetch(`${scheme}://example.test/users`)``,
`fetch(base + '/users')`) stay quiet. A shadowed or reassigned `fetch`,
`globalThis`, or URL binding (such as a parameter, local function, unrelated
import, mutable `let`, or reassigned global) does not establish a client.

When `URL` or `Request` (or `globalThis.URL` / `globalThis.Request`) refers to
the global constructor without shadowing, its first argument is read with the
same scheme prefix check, including through constant bindings and aliases.
`new URL('https://example.test/users', base)` counts even when `base` is
unknown because an absolute first argument ignores the base.
`new URL('/users', base)` counts only when the first argument is known to be
relative and `base` is itself a known HTTP or HTTPS address. Shadowed or
reassigned `URL`/`Request` constructors, mutated `URL` objects (`.href` or
`.protocol` writes), and relative paths with an unknown base stay quiet.

Known HTTP clients still count for any URL, including relative and unknown
URLs. This includes `import { fetch } from 'undici'`, a default import or
`require('node-fetch')` under any local name, and
`import * as globalThis from 'undici'` followed by `globalThis.fetch('/users')`.

A route that imports `export const api = axios.create()` and calls
`api.get("/orders")` crosses the same boundary as an inline client. The check
follows named and default exports, client factories, barrels, path aliases and
workspace imports even when the helper lives outside the route project.
A call like `net.api.get("/orders")` also counts when `net` is a namespace
import or a named namespace re-export. A computed member that could select
the client makes the call `unanalyzable`. A `Map` with a `get` method stays
quiet. A conditional choice between a client and a map makes the call
`unanalyzable`.

The same checks apply to static CommonJS loads such as
`const { api: http } = require("./client")` and to namespace factories such as
`made.getHttp().get("/orders")`. A redeclaration reads the previous value
before replacing it. If a branch or a loop that might run zero times leaves
a choice between a client and a collection, the check reports
`unanalyzable`. A namespace member hidden by a local export cannot contribute
a client to a computed lookup. CommonJS clients can be assigned directly
to `module.exports`, exported through a local variable or assigned to
`module.exports.api`. A Map exported the same way stays quiet.

A factory can return an imported client or configure interceptors before
returning a new one. Local `const`, `let` and `var` bindings keep the factory
result until reassignment. A route
crosses the boundary whether it calls that factory itself or imports the
result from a helper. If the factory creates a client but the return value
cannot be determined, the call is `unanalyzable` for both expression and block bodies. A factory that builds only
a Map stays quiet.

For an uncertain wrapper such as `() => wrap(axios.create())`, return the
client directly and keep the request outside the route directory.

Files selected as client/helper code must not live beneath configured server
route directories. The project configuration supplies the route scope.

The rule checks `.ts`, `.mts`, `.tsx`, `.cts`, `.js`, `.mjs`, `.jsx`, and `.cjs`
source files by default. When `tests.rust.packages`, `tests.dotnet.projects`, or
`tests.swift.packages` are configured, `.rs`, `.cs`, and `.swift` files inside
those configured scopes also participate: proven Axum/Actix/Rocket, ASP.NET Core,
and Vapor/Hummingbird routes establish route folders, and proven `reqwest`,
`HttpClient`/`HttpRequestMessage`, and `URLSession`/`AF.request` calls (including
dynamic paths) inside any established route folder are reported across both
same-language and cross-language pairs. Native files outside configured scopes
and non-source files (Markdown, JSON, MDX) do not establish route boundaries or
client violations.

Native calls can also produce an unresolved diagnostic when the receiver
type is unknown. A shared method name alone is insufficient. A possible
route needs a path and handler or closure. A possible client needs both
client type evidence in the file and a request shape. Rust looks for a
request chain reaching `.send()`. Swift checks `data`, `upload` or
`download` with a `URL` or `URLRequest`. C# checks HTTP-specific methods
such as `GetStringAsync` and `GetFromJsonAsync`. A `CreateClient()` result is
client evidence even for a shared name such as `GetAsync`. This applies to
chained calls and locals. A declared factory method returning an unrelated
type stays quiet. An untyped peer accessing a member that the enclosing
type declares as `HttpClient` can also produce a diagnostic. Ordinary map lookups,
`req.parameters.get("id")` and a mediator's `Send` stay quiet.

## Options and defaults

`excludes` is an optional list of route folders or files to leave outside the
boundary. Entries may be globs, root-relative paths, or literal path
components. It defaults to an empty list. Config loading rejects malformed globs. Configure the target server project
and its route globs separately; the rule does not infer a client directory
convention.

## Valid example

```yaml
# .no-mistakes.yml
projects:
  api:
    type: server
    root: backend
    routes: ['api/**']
rules:
  - rule: server-route-client-boundary
    projects: [api]
```

```ts
// backend/api/users/route.ts
import express from 'express';
const app = express();
app.get('/api/users', (_request, response) => response.json([]));
```

```ts
// backend/services/users-client.ts
import axios from 'axios';
export async function getUsers() {
  return axios.get('/api/users');
}
```

## Counterexample

```yaml
# .no-mistakes.yml
projects:
  api:
    type: server
    root: backend
    routes: ['api/**']
rules:
  - rule: server-route-client-boundary
    projects: [api]
```

```ts
// backend/api/users/route.ts
import express from 'express';
const app = express();
app.get('/api/users', (_request, response) => response.json([]));
```

```ts
// backend/api/users/client.ts
import axios from 'axios';
export async function getUsers() {
  return axios.get('/api/users');
}
```

The resolved Express route establishes the folder boundary; the Axios call
in its sibling file violates it.

Keep clients outside the folder even when Express registers a handler after
middleware, as in `app.use(express.json()).get('/users', list)`. A setting
lookup such as `app.get('env')` does not establish a route.

## Fix

Move the client/helper into the configured service/client area, or narrow the
route project if this directory is not actually a server route boundary.

## Analysis

### Effort

- Runs at `max` only. Configuring `effort: low` (on the rule, or as a repository or CLI default) is not an error: `check` records the warning `requested effort low; effective effort max because this rule has no low implementation` and runs the rule at `max`.

### Unanalyzable inputs

These native diagnostics follow the same `unanalyzable` policy as read and
parse failures. Use the actual type of the value. An explicit client or
router type can confirm a boundary violation. In that case move the HTTP
request into a service outside the route folder.

- **Unresolved Rust, Swift or C# HTTP client.** Bind the receiver before
  the request. For example, use `let client: reqwest::Client = pool();`,
  `let session: URLSession = pool()` or `HttpClient client = Pool;`.
  For an inherited factory, replace `Factory.CreateClient().GetAsync(url)`
  with `HttpClient client = Factory.CreateClient();` and call
  `client.GetAsync(url)` in the service. If the factory returns a store,
  use `UnrelatedStore client = Factory.CreateClient();` with its actual type.
  If the receiver is a cache, use its concrete type instead. For an
  untyped closure, annotate the parameter or bind its member to a typed local.
- **Unresolved Rust, Swift or C# route receiver.** Split the chain at
  the call that returns the router. For example, replace
  `GetRouter().MapGet(path, handler)` with
  `WebApplication app = GetRouter(); app.MapGet(path, handler);`.
  Use `let app: axum::Router = make_router();` or
  `let app: Application = makeRouter()` for the corresponding native router.
  A typed local also disambiguates a non-routing API.
- **Unresolved C# route attribute.** Qualify the attribute as
  `[Microsoft.AspNetCore.Mvc.HttpGet]` or import
  `Microsoft.AspNetCore.Mvc` in the file or owning project. For a custom
  attribute, qualify it with its own namespace, such as `[Custom.HttpGet]`.
- **HTTP client in a possible route folder.** Resolve the reported route
  receiver or attribute in this folder or an ancestor. If the folder
  contains a real route, move the client out of the route tree. Narrow
  the configured route globs if they included the folder by mistake.

Upgrade note: in-scope files that cannot be read, or parsed where this rule
requires parsing, now fail `check` under the default `unanalyzable: report`
instead of silently passing. Fix or exclude those inputs, or set
`options.unanalyzable: advise` or `ignore` to restore the previous successful
exit status for uncertainty alone. Independent definite findings still fail
under every policy.

Selected files that cannot be read as UTF-8 produce an `unanalyzable`
diagnostic instead of silently passing. Restore read access or repair the
encoding so the rule can verify the file. The shared `options.unanalyzable`
setting inherits the repository policy: `report` (the default) fails,
`advise` emits non-failing advice, and `ignore` omits uncertainty. Definite
violations remain failures under every policy, including when `effort: low`
falls back to `max`.

Configured scope, includes, excludes, and rule-specific exemptions still
select the inputs. Suppressions apply to both channels, including directives
retained in an invalid UTF-8 read error; source bytes are never reinterpreted
as analyzable code. Rule-level custom messages apply to these diagnostics.

TS/JS parse failures use the same policy for configured route candidates or
files under a verified route folder. The prepared runner consumes its existing
read/parse errors and boundary facts; it does not read or parse files again to
recover missing facts. The standalone rule reports the same failures.

## Suppression

Use a narrower project or route glob for intentional mixed folders. A file
directive is appropriate only for a legacy route-local helper with a documented
bundle boundary.

## Limitations

Discovery skips any directory segment named `node_modules`, `dist`, `.git`,
`.next`, `coverage`, `fixtures`, `target`, or `build`. A client call under
one of those names is not seen.

```ts
// backend/api/users/build/client.ts
fetch("https://example.test/users");
```

## Related rules

[`required-entrypoint-reachability`](required-entrypoint-reachability.md)
checks runtime registration; [`unique-exports`](unique-exports.md) checks
cross-file API-name collisions.
