# `server-route-client-boundary`

Keeps client/helper code out of server route folders.

Counterexample: `backend/api/users/client.ts` beside route definitions.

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

## Valid example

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

An Express registration such as `app.use(express.json()).get('/users', list)`
establishes the same boundary. Reading a setting with `app.get('env')` does
not register a route.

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

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/server-route-client-boundary.md).
