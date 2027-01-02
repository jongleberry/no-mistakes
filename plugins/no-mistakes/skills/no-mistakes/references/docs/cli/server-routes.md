# `no-mistakes server routes`

For packages declaring `@sveltejs/kit` or `astro`, filter by the endpoint
module, for example `server routes src/pages/rss.xml.ts --format json`.
Use literal SvelteKit `kit.files.routes` and `kit.paths.base`, or Astro
`srcDir` and `base`, when overriding defaults. A dynamic directory or base produces
one warning at the config file. No endpoints are listed for that app.
Look for both paths when the route has a single optional segment. Named re-exports count; `export *` wildcard re-exports and unreadable `package.json` manifests emit warnings instead of dropping handlers silently. Query keys are unknown for these handlers.
This inventory includes prerenderable handlers and does not change test plans.

List extracted server routes, including configured language HTTP
registrations (Django, Flask, FastAPI, Go, Rails, Laravel static resource
forms, Symfony, Rust, ASP.NET, Spring Java/Kotlin, Phoenix verb literals and
`resources` macros) and Remix file-based route modules under `type: remix` project roots
(`app/routes/users.$id.tsx` → `/users/:id`). Remix is not a Playwright
frontend app: this index does not change Next.js coverage or fetches.

For loop registrations, use a literal string array, a module constant, or
`Object.keys` / `Object.entries` over a fixed object. Both `for...of` and
`.forEach` accept a path binding or a template with one substitution.
Check stderr for unresolved iterations at the registration line.

Configure the Next.js project root to include explicit HTTP exports in
App Router `route.{js,jsx,ts,tsx}` modules. GET and HEAD appear separately
when both are exported. A backend route glob does not select Next.js files.
To clear the warning, replace the runtime `export *` with named exports such
as `export { GET, POST } from "./handlers"`. Adding names alongside the star
lists those handlers but leaves the warning in place.

Next.js App Router metadata files found by the existing app discovery
contribute GET routes under framework `nextjs`. Generated `robots`,
`manifest`, `sitemap`, icon, and image modules use Next.js public output
names, including route-group and parallel-route hash suffixes and `-`
placeholders where Next.js uses them; static metadata files keep their
literal filenames. A metadata file outside the app route root adds no route.
Runtime-generated sitemap or image ids and an unreadable `basePath` omit the
route with a diagnostic. Follow local runtime `export *` chains when checking
an omitted metadata route. A missing or external star target also causes
omission because the generator cannot be ruled out. Type-only stars and
`export * as name` do not forward generators.

TanStack Start server routes registered with
`createFileRoute("/api/...")({ server: { handlers: { ... } } })` (including
`({ createHandlers }) => createHandlers({ ... })`) and
`createServerFileRoute("/api/...").methods({ ... })` are reported under
framework `tanstack-start` (`$id` → `:id`, `$` → `**`, `[.]` unescaped, `_`
segments stripped, `ANY` → `all`). Dynamic paths or handler expressions emit a
warning; UI-only routes without `server.handlers` emit nothing. Playwright `request.<verb>(...)`, `request.fetch(...)`, `page.request.*(...)`,
`context.request.*(...)`, and `request.newContext()` calls (including
`beforeAll` assignments from `playwright.request.newContext()`) link only when
bound from `test`, a hook, `test.extend`, or an explicit `@playwright/test`
type annotation. Relative `test` imports (including custom fixture names and
re-exported aliases) are followed through the import graph and accepted only
when they come from `@playwright/test`, directly or through `test.extend`.
Custom fixtures typed as `Page`, `BrowserContext`, `APIRequestContext`, or
`Playwright` in `test.extend<T>(...)` (including renamed destructuring) are
verified locally and across re-exports. Unrelated helpers and locally
shadowed `fetch` are ignored.

For TanStack Start contracts, query reads in method shorthand and in
`GET: { middleware, handler }` count toward the handler's contract. An unreadable
registration names the affected route file so plans can keep possible callers.
Playwright plans follow relative fixture imports, including helpers imported
by another helper. A changed server route selects specs whose own requests or
imported helpers call that route. Importing a shared fixture alone does not
select a spec.

`server edges` includes Playwright requests from specs while excluding ordinary
client calls and server registrations in tests.
Fixture verification follows namespace calls such as `fixtures.test(...)` and
re-exports until it finds the binding or exhausts the graph. An unreadable
fixture import warns at the request. A URL built from an explicit context
warns when the project has no origin to compare. A `baseURL` template warns
when the project URL is unreadable because its path prefix is unknown.

Root-relative paths and templates prefixed with Playwright's
`baseURL` fixture link directly (preserving any path prefix in a readable
`baseURL`). Relative literals resolve through a readable Playwright `baseURL` or
warn. Literal absolute and protocol-relative URLs (including templates) link
when their origin equals a readable `baseURL`, warn when an applicable
`baseURL` cannot be read, and stay silent for other
sites when applicable `baseURL` values are readable or unset. `server edges`
reports unreadable requests in diagnostics with file and line.
Use a literal `baseURL` in `request.newContext` to override the project URL.
An omitted option inherits the project setting. Other origins stay external.
For helpers shared across projects, URL resolution uses the helper path before
importing specs are known. Different project base URLs can therefore miss a
route. Put `handler` after an unknown spread to make its query contract clear.
Unknown leading template interpolations (such as
`` `${process.env.API_URL}/api/items` ``), dynamic or missing URLs, and
computed methods (`request[method](...)`) produce a
`playwright-backend-unreachable` warning (at most once per call site) naming the
calling file without adding tests to the plan.

Use literal Spring `value` or `path` strings or arrays and explicit
`RequestMethod` values. Conditions such as `produces` do not filter callers.
For Symfony, set `tests.php.framework: symfony` and include the controller and
its `config/routes` files under the same app. Use literal directory imports and
prefixes in YAML or PHP. Directory imports can omit the type and trailing
slash. Repeated imports retain every known path. A warning
about a missing prefix means the local route may need an additional mount.
Use Symfony method strings or `Request::METHOD_*` constants. Use literal paths
or arrays keyed by locale. A bare `#[Route]` supplies an empty path. Nested
trait and inherited routes use the consuming class prefix. Check both URL lengths for trailing
parameters with defaults. For both frameworks an unresolved verb warns and
matches all methods (`*`), and an unresolved class prefix warns and retains
the method path.

FastAPI `APIRouter` and `include_router`, Gin and Echo group helpers, Actix
scopes, Axum nesting and Rocket `mount` calls contribute one row per known
mounted path. A Go helper can take multiple routers. Each route uses its
receiver's argument, including groups derived from that parameter and
forwarded to another helper in the same file, package or an explicitly
imported package. For a Go import without an alias, the package declaration
can supply the local name even when the import path ends in `/v2`.
An empty route path on a Gin or Echo group parameter names the group
itself. If the caller passes `app.Group("/users")`, then `g.GET("", list)`
registers `GET /users`. A derived group adds its own prefix.

Rocket mounts and Actix services resolve handlers in the Cargo target
that owns the registration. A test or example can have its own imports
and handlers without redirecting a binary's routes. A binary can also
refer to its library's handlers by crate name. Handler lookup follows
explicit and glob re-exports in that library or a workspace dependency.

A FastAPI decorator can use a router imported as `from users import router`
or through a module alias such as `import users as views`. The route keeps
the decorator's file and line and uses the provider's known mounts. Passing
that router to a call the analyzer cannot follow keeps the raw path too
and warns at the call.

When a known router or handler has an unreadable mount prefix, the report
warns and keeps its unmounted path alongside any readable mounts. FastAPI
uses `fastapi-route-unresolved`. A Go route whose parameter cannot be
identified also keeps its raw path with a warning.

Rocket recognizes `routes![...]` and builder chains starting with
`rocket::build()` or `rocket::custom()`. In a direct builder chain, Rocket can
also follow an immutable local such as `let extra = routes![index];` in
the same block. An unreadable list on a recognized mount produces a
warning. When the analyzer cannot identify the handlers in that list,
a handler mounted elsewhere may appear only at the known path.
A variable receiver and variable route list alone do not identify a Rocket
mount. Handlers with no visible mount keep their original paths.

Check the warning location before using a raw route as an endpoint. For
Go, match the argument at the receiver parameter's position. For Rust,
check the module and block imports, including `use crate::handlers::{self}`,
and disambiguate competing globs with an explicit import.

A destructured router from a fixed awaited import keeps its Express mount
prefix. For example, `const { default: child } = await import("./items")`
can supply the router to `app.use("/api", child)`.
The same prefix applies to an imported factory called
inline with `app.use("/api", createRouter())` or saved before mounting.
A later initializer in the same `const` declaration can use the imported
binding. Route paths and mount prefixes can also come from string constants
destructured from a fixed awaited import.

```sh
no-mistakes server routes --format json
no-mistakes server routes /api/users --format human
```

Use this to confirm static route ownership without starting the server. An
argument is a route or a file. A file may be root-relative, start with `./` or
`../`, or be absolute. A file that does not exist (and is not a route filter
or deleted file known to Git) is an error with exit code 2. See
[paths that do not exist](README.md#paths-that-do-not-exist). The reported `route` and `rawPath` values keep their
existing normalization for optional and repeating parameters. In `server edges`
and `server contracts`, client matching uses the complete route pattern for
optional and repeating parameters (`:name?`, `:name*`, `:name+`), while the
reported `route` stays normalized.

When tracing a test plan, compare the request against the fixed parts of
`rawPath`. For `/posts/:id.csv`, a bare identifier or a known `.json` suffix
cannot match. Check for a computed tail, an encoded dot or a separate
catch-all registration if a test is still selected.

For `dependents`, `server related`, `server edges`, and test plans, computed
requests (`fetch`, `page.request`, configured HTTP clients) such as
`/posts/${value}` keep every possible matching route regardless of sibling
routes or registration order. For navigations (`href`, `to`,
`router.push`/`replace`/`prefetch`, and redirects), when a configured page
matches with certainty, only the page is linked—not a suffixed server route
that matches only if an unknown value contains the suffix; navigations with the
suffix written out or with no certain matching page still link the suffixed
route. Check `uncertain: true` in JSON output for TypeScript client matches
whose dynamic interpolation or unknown caller HTTP method cannot prove a
route's fixed affix, converter, or verb (wildcard/unknown route methods and
non-TypeScript clients such as Python, Ruby, Elixir, Go, Rust, PHP, Java,
Kotlin, C#, Dart, and Swift are not marked uncertain).

For Fastify, follow the `@fastify/autoload` registration to check a plugin's
public path. With `dir: path.join(import.meta.dirname, 'routes')`, a GET on
`/boats` in `routes/harbor/index.ts` appears as `/harbor/boats`. The filename
adds no segment. Node path joins and resolves can also start at `__dirname`.
Use literal `dirNameRoutePrefix: false` to drop folder names, `routeParams: true`
for parameter folders such as `_id`, and `options.prefix` for a shared base.
A plugin's `autoPrefix` replaces the folder part and `prefixOverride` replaces
the autoload prefix. Enclosing Fastify scopes still apply. Set `appendAutoPrefix: true` to keep the directory before
the plugin prefix. Autoload concatenates the base and plugin prefix literally.
Include a leading slash in `autoPrefix` to separate them. An index file excludes
sibling files. Default hook files never count as ordinary plugins. Autoload's
default script pattern skips `.jsx` and `.tsx` plugins, and a custom
`scriptPattern` produces a warning. A plugin exporting
`autoload = false` contributes no routes. With `encapsulate: false`, routes
inherit the parent scope directly. The `fastify-plugin` wrapper also uses the
parent scope unless its options set `encapsulate: true`. A bare relative directory depends on the
runtime working directory, so use a module-relative path join. A computed prefix, options spread, custom file selection, or enabled `autoHooks`
produces a warning at the registration. Check the runtime configuration for
omitted endpoints before concluding a client has no matching server route.

Node APIs: `serverRoutes(options)` and `serverRouteList(options)`.

For NestJS, keep the controller, module and top-level bootstrap together for
static mounting. Use literal controller paths and an explicit
`VersioningType.URI` with `@Version`. Fastify supports inline registration
callbacks with a literal prefix and `route({ method, url, handler })`.
Inspect `serverRoutes().diagnostics` for unresolved registrations.
Client edges include default Axios imports with literal request options and
`fetch(new URL("/path", location.origin))`.

For Hono, chain registrations from the constructor or a named app.
Keep each `basePath` literal or use a local string constant. The prefix
applies to subsequent calls on the returned app. For example,
`app.basePath("/park").get("/owls", list).post(save)` registers both
verbs at `/park/owls`. Mount named children with `route("/park", birds)`.
Use literal paths, local string constants or imported strings. Named
re-exports work for paths, handlers and child apps. Keep the exporting
files in configured scope even when using `--filter` to select route files.
Use `app.use(factory())` for custom middleware. For `app.use(paths.fromBase(), handler)`,
return a literal or a top-level string constant from an imported zero-argument
helper, or use a local factory that returns a literal path builder. The
constant can use `as const` or `satisfies` and remains visible after a
`declare module` block. Overloads use the implementation. For same-file
builders, pass the literal directly to avoid an unresolved path warning.
A template with substitutions or a reassigned builder (including a named
default export) warns at the call and leaves that route out. Unknown middleware
factories keep `/*` without a warning. In verb position, calls
to factories imported from `hono/*` or `@hono/*` count as handlers, including
aliased imports. An uncertain call keeps the current path with a warning.
Use an explicit path to disambiguate it. Known string builders and unresolved
member reads clear the current path and produce a warning.
Check `serverRoutes().diagnostics` for unresolved paths before relying
on a missing endpoint.

For Koa, use literal router prefixes and mount children with
`parent.use("/east", birds.routes())`. For a relative default import of
a local router facade, import `koa` in the same file, construct the router at module scope and pass both
`birds.routes()` and `birds.allowedMethods()` to top-level `use` calls.
The router declaration can be exported. Chaining also works, as in
`app.use(birds.routes()).use(birds.allowedMethods())`.

When checking a GET registration, look for the handler. A direct one-argument
Express or unknown receiver lookup such as `fields.get("shade")` contributes
no route, and on an unknown receiver a `.get()` or `.delete()` call whose
remaining arguments are only literals or options objects with known,
non-computed keys and no `handler` property or method (including inside `as`
or `satisfies`, such as `configService.get("mail.host", { infer: true })`)
contributes no route either. Fastify-style options objects with a `handler`,
a spread, or a computed key remain extracted. A chained `router.route("/cloth").get(list)` has a handler.
On a known Express app, chain a handler after `use`, `enable`, `disable`,
two-argument `set`, `engine`, `param` or a previous registration such as `all`.
Both `app.set('view engine', 'pug').get('/users', handler)` and
`app.use(express.json()).route('/users').get(handler)` register `GET /users`.
You can also save `const users = app.use(middleware).route('/users')`
and call `users.get(handler)`. Use a literal like `app['use'](middleware)`
when accessing middleware methods by key.
One-argument `set` and `get` read settings. Start a new chain on the app
after either lookup or after `listen`, which returns a server.

For Express, include the path constants, barrel files and router factories
in the configured route sources. Use a string or a template without
substitutions for an imported path. In a factory, assign the router to a
local constant and return it directly. Check warnings at the mount before
assuming a child is reachable without a prefix.

Keep saved `router.route("/users")` calls on the returned router. A default
arrow or function expression can return it. Use `--filter` on the child
file to check inherited prefixes. For arrays, inspect each unresolved
path or router alongside the static entries. A computed string such as
`process.env.PREFIX.trim()` needs a static replacement to verify the mount.

Use a literal or an imported string constant for a mount prefix. An opaque
property or call such as `config.apiPrefix` or `getPrefix()` can also be
middleware. Without path evidence, `use()` keeps the child at `/` silently.

Check the module name in `app.use(require(source), router)`. A dynamic
source can supply a prefix, so the report withholds that mount. In saved
and chained `route()` arrays, check warnings for unreadable entries even
when literal siblings appear in the list.

If a wildcard import supplies `urlpatterns`, inspect the imported module for
routes missing from the copy. Use a local list with explicit `include()`
entries to make those mounts traceable.

For a Django child with an unresolved mount, inspect the parent named in
the warning. Use a literal prefix in `path()` so callers can be traced.
Check `impacted-checks` warnings by file and line. Two entries in the same
URL configuration can need separate fixes.

An imported factory result can produce a receiver warning with either a
literal decorator path or a same-file string constant. Run the package
tests when the receiver cannot be verified.
