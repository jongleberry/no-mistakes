<!-- cspell:ignore Subrouter -->

# `no-mistakes server routes`

The inventory lists routes the analyzer can identify from server registrations.
It makes the exposed endpoint surface available for review.

Packages declaring SvelteKit or Astro contribute filesystem endpoints. For
example, `src/routes/(shop)/items/[id]/+server.ts` exporting `GET` contributes
`GET /items/*` in SvelteKit. Astro's `src/pages/rss.xml.ts` contributes
`/rss.xml`. The inventory describes source handlers, including handlers that
can generate static output. It cannot establish which run at request time.
SvelteKit `fallback` and Astro `ALL` appear as `*`. Parameter matchers are
not executed. A single optional segment yields both paths. For example,
`opt/[[lang]]/x/+server.ts` contributes `/opt/x` and `/opt/*/x`. Several
optional segments retain `:name?` syntax, and `**` denotes rest parameters.
An unreadable route directory or base produces one warning per config file.
The warning points to the unresolved setting and explains why the app has
no endpoints in the inventory. An unreadable `package.json` or an `export *`
wildcard re-export in an endpoint module also produces a warning naming the
file and line instead of dropping handlers silently.

A registration inside a fixed loop contributes one route per readable path.
For example, iterating over the keys of `{ "/a.txt": 1, "/b.txt": 2 }` exposes
both paths at the same registration line. When the list is unknown, a warning
identifies the registration file and line.

Inside a configured Next.js App Router root, a `route.ts`, `route.tsx`,
`route.js`, or `route.jsx` module contributes its explicit runtime HTTP
exports. A module exporting GET and HEAD lists both, even when a separate
backend project restricts its own route files. Files outside the app root
and private folders do not become handlers. Named re-exports count as
explicit handlers. A runtime `export *` warns at the export because it
can hide additional methods. Type-only and namespace exports do not
forward individual handlers.

Next.js App Router metadata files found by the existing Next.js app discovery
also contribute GET routes that match `HEAD` requests implicitly without
listing `HEAD` as a separate route. Root `robots` and `manifest` modules map to
`/robots.txt` and `/manifest.webmanifest`; static root files keep their
literal filenames. `sitemap` maps to `sitemap.xml`. Generated `icon`, `apple-icon`,
`opengraph-image`, and `twitter-image` modules, their static image files, and
static `opengraph-video` files map inside their route segment. Generated
`.js`, `.jsx`, `.ts`, and `.tsx` modules use Next.js public output names,
while static metadata files keep their literal filenames. Route groups,
parallel segments and dynamic segments follow the same route normalization as
pages, including Next.js route-group and parallel-route hash suffixes and `-`
placeholders where Next.js uses them. A metadata file outside the app route root adds no route. When
`generateSitemaps`, `generateImageMetadata`, or the app's `basePath` hides the
public address, the inventory omits that route and emits an unanalyzable
metadata diagnostic instead of guessing. This includes generators forwarded
through local `export *` chains. When a metadata module or `export *` target
cannot be parsed, read, or resolved from prepared facts, the route is also
omitted with a warning that names the file or import that could not be checked
rather than claiming a runtime generator exists. A namespace export or a
verified star without a generator leaves the normal address intact.

Spring and Symfony routes include the class prefix and declared HTTP methods.
For example, a Spring `@RequestMapping(path = "/bins", method = RequestMethod.POST)`
under `/shop` contributes `POST /shop/bins`. Both frameworks warn when a class
prefix or HTTP method is unreadable. A missing prefix leaves the method path
visible. An unknown verb leaves the path visible with `*` so HTTP clients
still count toward test selection.

Symfony applies directory import prefixes even when YAML or PHP omits the
loader type. It warns about unreadable route files and uncertain prefixes.
A class prefix alone no longer appears as a separate wildcard route
unless the class handles the request through `__invoke`. Bare attributes
contribute an empty path. Each repeated attribute and each
literal localized path contributes a route. Controllers inherit methods from
base classes and nested traits. An override replaces the inherited route,
while a trait alias keeps it. Symfony's
`/inline/{id<\d+>}` appears as `/inline/{id}`, while `/pages/{page<\d+>?1}`
contributes both `/pages` and `/pages/{page}`. These path patterns track
possible callers without executing the regular expressions.

Express mounts keep their prefix when the router comes from a destructured
awaited import. For example, `const { default: child } = await import("./items")`
followed by `app.use("/api", child)` puts the child route `/items` at
`/api/items`.
The same prefix applies to an imported factory called
inline with `app.use("/api", createRouter())` or saved before mounting.
A later initializer in the same `const` declaration can use the imported
binding. Route paths and mount prefixes can also come from string constants
destructured from a fixed awaited import.

A direct Express or unrecognized receiver call such as `app.get("theme")`
or `fields.get("color")` has no handler and contributes no endpoint.
On an unrecognized receiver, `.get()` and `.delete()` calls whose remaining
arguments are only literals or options objects with known, non-computed keys
and no `handler` property or method (looking inside `as`, `satisfies`, and
similar TypeScript wrappers) — such as
`configService.get("mail.host", { infer: true })` or
`cookies.delete("session", { path: "/" })` — likewise contribute no endpoint.
Fastify-style options objects that contain a `handler` property, method, or
shorthand, a spread, or a computed key remain extracted.
Both `app.get("/colors", list)` and `app.route("/colors").get(list)`
register a GET route.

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

Express handlers keep their paths after `use`, `enable`, `disable`, two-argument
`set`, `engine`, `param` or a route registration such as `all`. Both
`app.set('view engine', 'pug').get('/users', handler)` and
`app.use(express.json()).route('/users').get(handler)` register `GET /users`.
Literal middleware names such as `app['use'](middleware)` also keep the receiver.
Saving `const users = app.use(middleware).route('/users')` before
`users.get(handler)` preserves the same route.
The chain must start on a known Express app or router. One-argument `get`
and `set` read settings, and `listen` returns a server. Each ends the chain.

Express paths and mount prefixes can come from imported string constants.
A named re-export keeps the original router's mount, as does a factory that
returns a local router directly. For example, mounting a factory at `/api`
puts its `/users` route at `/api/users`. The analyzer also follows a saved
factory result, an anonymous default factory and a direct return of an
existing router. An unresolved route path or a known router with an
unresolved prefix produces a warning at the registration.

A saved `router.route("/users")` belongs to the router returned by its
factory. A default arrow or parenthesized function can also create a router.
Same-named factories in separate blocks keep their own routes. For arrays
such as `app.get(["/local", importedPath], handler)` or
`app.use("/api", [router])`, static entries keep their paths even if
another entry cannot be resolved. Filtering to a child file keeps the
parent's mount evidence and warnings. A conditional return that leaves
the owner uncertain contributes no speculative route.

Saved and chained `router.route(["/users", path, "/accounts"])` registrations
keep both literal paths. An unreadable entry produces a warning. When
`app.use(require(process.env.PREFIX_MODULE), router)` might supply a prefix,
the report omits routes through that mount and keeps other mounts of the
same router. Middleware such as `require("cors")()` still allows a root mount.

Express accepts middleware before a router in `app.use(middleware, router)`.
Without evidence of a path, the inventory keeps that router at `/`. A
computed value such as `config.apiPrefix` or `getPrefix()` can look identical
to middleware. In that case the root path remains without a warning.
A string operation such as `process.env.PREFIX.trim()` gives evidence
of a path. The analyzer warns and omits the unresolved mount.

A computed `Bun.serve` route key such as `["/api/" + segment]` produces a
warning with the file and line when its path cannot be determined. Static
siblings remain in the inventory. A disabled route with value `false` adds
neither a route nor a warning.

TanStack Start server routes registered with
`createFileRoute("/api/...")({ server: { handlers: { ... } } })` (including
`({ createHandlers }) => createHandlers({ ... })`, block/function bodies, and
same-file `const` options, `server`, `handlers`, spreads, and method keys) and
`createServerFileRoute("/api/...").methods({ ... })` are reported under
framework `tanstack-start` with no extra configuration. Route groups `(group)`,
pathless leading `_` segments, and trailing `_` non-nested markers are stripped;
`[...]` escapes stay literal (including `[$]`, `[_]`, and `[.]`); `$id` becomes
`:id`, `$` splats become `**`, `{-$name}` matches optional segments, and affixed
`{$name}` / `{$}` segments use `<str:name>` / `<path:splat>`. `ANY`/`ALL` map
to `all`. Later `server`, `handlers`, or method entries override earlier ones.
UI-only `createFileRoute` calls without `server` (and static options without
unresolvable spreads or computed keys) emit neither routes nor warnings.
Unanalyzable route paths, route options or spreads, `server` objects or
spreads, handler objects or spreads, or computed handler keys (including spreads
past the depth limit) produce a warning at the registration. The warning names
the route file so plans retain possible callers when that file changes.
Server contracts read query keys from method bodies and from the function in
`GET: { middleware, handler }`, including methods supplied through spreads.
Angle brackets in Python path converters keep their existing route counts and
project HTTP matching behavior.

Playwright `request.<verb>(...)`, `request.fetch(...)`, `page.request.*(...)`,
`context.request.*(...)`, and `request.newContext()` client calls (from
`request`, `playwright.request`, or a `@playwright/test` namespace import,
including `let api; test.beforeAll(async ({ playwright }) => { api = await playwright.request.newContext(); })`)
link only when derived from a callback passed to `test`, one of its hooks, or
`test.extend`, or from a parameter with an explicit `@playwright/test` type
annotation (`APIRequestContext`, `Page`, `BrowserContext`, or `Playwright`).
Relative `test` imports (including custom fixture names and re-exported aliases)
are followed through the import graph and accepted only when they come from
`@playwright/test`, directly or through `test.extend`. Custom fixtures typed as
`Page`, `BrowserContext`, `APIRequestContext`, or `Playwright` in
`test.extend<T>(...)` (including renamed destructuring such as
`async ({ secondaryPage: tab }) => tab.request.post(...)`) are verified locally
and across re-exports. Unrelated helpers and shadowed locals (including locally
shadowed `fetch`) are ignored.

`server edges` includes Playwright requests from specs while excluding ordinary
client calls and server registrations in tests.

`server edges`, `server related`, and `dependents` match known HTTP methods
when both the caller and the route declare one. `HEAD` requests match `GET`
routes unless an explicit `HEAD` route matches the same path; `all` and `use`
routes and route modules exporting multiple methods match each declared verb.
An unknown caller method against a specific route method keeps the link and
marks it `uncertain: true`; wildcard or unknown route methods are not marked
uncertain.
Fixed prefixes and suffixes around dynamic path segments (such as `:name.md`
or `v-:name.md`) must agree for literal paths. Test plans keep method
alternatives and compare those fixed parts. For `/posts/:id.md`, a request for
`/posts/a.json` or `/posts/a` cannot reach the handler. Plans keep
`/posts/a%2Emd` because a router may decode the dot.

For `dependents`, `server related`, `server edges`, and test plans, computed
HTTP requests (`fetch`, `page.request`, configured HTTP clients) such as
`/review/${value}` or `/api/docs/${name}` keep every possible matching route
regardless of sibling routes or registration order, and never narrow a test
plan because a plain sibling exists. For navigations (`href`, `to`,
`router.push`, `router.replace`, `router.prefetch`, and redirects), when a
configured page matches the navigation path with certainty, only the page is
linked—not a suffixed server route that matches only if an unknown dynamic
value happens to contain the suffix. A navigation with the suffix written out
(such as `/article/${slug}.md`) or with no certain matching page still links
the suffixed route (marked `uncertain: true` when dynamic). Matches whose
dynamic interpolation or unknown caller HTTP method cannot prove a route's
fixed affix, converter, or verb are marked `uncertain: true`. A match is
reported as certain when any call reaching that edge or shortest-depth node is
certain. `uncertain: true` covers TypeScript client paths (native `fetch`,
configured TypeScript HTTP clients, and Playwright requests). It leaves out
non-TypeScript client paths: legacy `client_calls` (Python, Ruby, and Elixir)
and non-TypeScript `HttpCall` emitters (Go, Rust, PHP, Java, Kotlin, C#, Dart,
and Swift).

Fixture verification follows namespace calls such as `fixtures.test(...)` and
re-exports until it finds the binding or exhausts the graph. An unreadable
fixture import warns at the request. A URL built from an explicit context
warns when the project has no origin to compare. A `baseURL` template warns
when the project URL is unreadable because its path prefix is unknown.
If a Playwright config fails to load or its projects cannot be discovered,
requests that depend on that origin warn at the call site and name the config.
Dynamic paths still warn about the path itself. A project can override
`testDir`, `testMatch` and `testIgnore`, so a spec outside the root scope
may still belong to an unresolved project. When ownership is uncertain,
the warning mentions both the path and the possible config problem.
A readable config can still supply a matching origin.

Root-relative paths and templates prefixed with Playwright's `baseURL` fixture
link directly (preserving any path prefix in a readable `baseURL`). Relative
literals (such as `"api/items"`) resolve through a readable Playwright `baseURL`
or warn when none is readable. Literal absolute and protocol-relative URLs
(including templates) link when their origin equals a readable `baseURL`, warn
when an applicable `baseURL` cannot be read, and
stay silent for other sites when applicable `baseURL` values are readable or
unset.

A request client created with `request.newContext({ baseURL })` resolves paths
against its own literal URL. The project URL supplies an omitted option and
determines whether the resolved origin is local. An unreadable override warns
for calls that depend on it. Absolute URLs and the explicit `baseURL` fixture
remain independent of the client. `server edges` reports unresolved requests
in diagnostics with the calling file and line.

Templates starting with an unknown
interpolation (such as `` `${process.env.API_URL}/api/items` ``), dynamic or
missing URLs, and computed methods (`request[method](...)`) emit a
`playwright-backend-unreachable` warning (at most once per call site) naming the
calling file without adding tests to the plan.
Playwright plans follow relative fixture imports, including helpers imported
by another helper. A changed server route selects specs whose own requests or
imported helpers call that route. Importing a shared fixture alone does not
select a spec. Request URLs are resolved before the graph identifies importing
specs. A helper under one project's test directory can therefore miss a route
when a spec in another project imports it with a different base URL.

An unresolved spread in a TanStack Start handler object warns because it can
replace the handler and its query parameters. A later explicit handler wins.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-routes.md)

A NestJS controller can expose the same handler under several paths. For a
locally bootstrapped module, a global prefix and URI version precede each
controller path. The handler keeps its query keys on every path. Fastify
route objects in inline plugins inherit the registration prefix, so callers
can match the public endpoint without adding an unmounted alias.

Fastify's `@fastify/autoload` adds the folders below the registered directory
to each plugin's public path. For example, loading `routes` exposes a local
`/boats` in `routes/harbor/index.ts` at `/harbor/boats`. A plugin directly
under `routes` gains no folder prefix. When a callback or hook makes the
prefix unknown, the graph warns and omits the affected endpoints. Other
registrations remain visible.

Hono chains follow registration order on both constructors and named apps.
For example, `app.get("/fern", show).basePath("/pine").get("/seed", show).post(save)`
registers GET `/fern` and both GET and POST `/pine/seed`. Each `basePath`
adds to the prefix for later registrations and resets the current path to
`/`. The original app keeps its own prefix. An unresolved prefix produces
a warning and leaves affected routes out of the inventory.

A verb with only handlers reuses the current path. The last path in `on`
becomes current, as does the middleware path in `use` (default `*`).
For example, `app.use(cors()).post(auth, save)` registers middleware and
POST at the wildcard path. A lone unresolved path identifier clears the
current path, so later handlers cannot be attributed to a stale endpoint.

A bracketed literal such as `app["get"]` keeps the same prefix as
`app.get`. A new app declared inside a block has its own current path.
For a leading import, a resolved string export selects the path and a
resolved function export registers a handler. Middleware factories imported
from `hono/*` or `@hono/*` keep the current path. For example,
`app.get("/books", list).post(zValidator("json", schema), create)`
registers both GET and POST at `/books`.

For `app.use(paths.fromBase(), handler)`, the report follows imported
helpers to a literal path, including one returned by a factory-built
function. A helper can return a top-level string constant wrapped in
`as const` or `satisfies`. A nested `declare module` block leaves those
constants in scope. A named function that returns itself still counts as
middleware, even if a module constant has the same name.

TypeScript overloads use the implementation. An imported builder can
supply the path directly. A same-file builder call warns and clears the
path, with or without overloads. A template with
substitutions or a reassigned builder, including a named default export,
also produces a warning at the call and no route. Middleware and calls
without evidence of a path keep the wildcard `/*` without a warning.

An uncertain call in verb position may be middleware. The report keeps
the registration and subsequent handlers at the current path and warns
that the path is uncertain. A known string builder such as `() => "/other"`
or an unresolved property read warns and clears the path to avoid
attributing handlers to a stale endpoint.

Named re-exports preserve handler, path and child app identity. A file
filter selects the reported registrations while keeping evidence from
other files in the configured scope. An unresolved child produces a
warning instead of a guessed mount.

Hono v4 registers `use` for all methods and `mount` for all methods under
a wildcard. Neither `route` nor `mount` changes the current path. Ending
a chain with `onError` or `notFound` preserves earlier registrations.
A lookup such as `params.get("color")` on a `URLSearchParams` instance
does not declare an endpoint.

A Koa router mounted inside another router inherits the full chain of
prefixes. For example, a router with prefix `/birds` mounted at `/east`
under `/grove` exposes `/grove/east/birds`. Reporting `/east/birds` as
well would let a client appear to match an endpoint the app never serves.

A locally re-exported constructor retains its prefix when the router is
exported or its two middleware registrations share a chain.

### Empty paths in a route group

A handler registered at `""` can answer at the group path itself. For
example, a Fiber group at `/stock/bins` with `Get("", list)` answers at
`/stock/bins`, including when `*fiber.Group` is passed into a helper.
An Actix scope with `.route("", web::post().to(add))` likewise keeps its
enclosing path. A Go group passed in from another file can have an
unknown parent prefix.

### Go router registrations

Gin registrations can use `gin.IRouter` or `gin.IRoutes` as well as a concrete
engine or group. All supported Go routers report inline handlers, including
Gin, Chi, Echo, Fiber and `net/http`. For example, an inline function passed
to `http.HandleFunc` supplies a route and a registration line. A matching
client request can link to the registration file even though the handler
has no separate named declaration.

Fiber and Chi `Route` and Chi `Group` follow inline closures and named
callbacks, preserving enclosing prefixes across files and nested calls.
Fiber and Chi `Mount` follow returned sub-routers (functions, saved
variables, and struct methods) and warn when a prefix, callback, or target
cannot be resolved while keeping raw routes visible. Chi also reads
`Method` and `MethodFunc` registrations with literal or `http.Method*`
verbs. Gorilla `mux` reads `PathPrefix`, `Subrouter`, and chained
`Methods` calls, and `net/http` follows `http.StripPrefix` around local or
in-module `ServeMux` instances without warning on `http.FileServer`.

### Django URL configurations

A static `include("shop.inner_urls")` mounts the child routes under the
parent prefix. Each route points at its declaration in the child file.
HTTP dependency queries use the same mounted paths. A local list or tuple
can supply patterns by name. Reassigning `urlpatterns` replaces earlier
entries unless the new expression includes them. A copy such as
`copy = [*urlpatterns]` keeps the entries present at the time of the copy.
If a wildcard import may supply `urlpatterns`, a copy keeps the warning
about unresolved patterns alongside any known additions. Assigning a fresh
local list clears the uncertainty.
A Django `<uuid:id>` matches a lowercase, hyphenated UUID, including in a
filename such as `<uuid:id>.json`. Flask also accepts uppercase hexadecimal
digits. A dynamic client segment can match either UUID converter in the
middle or at the end of a path, including within a filename.
Literal `path` entries and simple anchored `re_path` patterns keep their
source lines. Unresolved includes, dynamic paths and regular expressions
that cannot be reduced to a literal generate diagnostics.

A published REST framework `DefaultRouter` or `SimpleRouter` registration
contributes collection and detail patterns. These patterns describe the
registration. They do not establish which actions a view set implements.

For example, a registration under `orders` produces `/orders` and
`/orders/*`. A client request for `/orders/42` matches the detail pattern.
Mounts in excluded test files do not change the production paths. The
collector follows `append` and `extend` on `urlpatterns` and local lists
and omits registrations inside `if`, `for`, `try` and other compound statements
from both route reports and HTTP edges. These registrations produce a warning.
The `routes`, `edges` and `related` server commands report these warnings on
standard error. A helper that receives the pattern list, even through a dictionary,
a nested call or an assignment, can warn even if it only reads the list. An included
module without a readable `urlpatterns` assignment also triggers a warning.

A resolved include also creates a route dependency from the parent URL
module to the included file. Changes to the child can therefore affect
tests of its parent. Format suffixes and language prefixes can add more
URLs than the literal paths show. The report flags those variants and
unanchored regular expressions as unresolved. HTTP dependency queries
and test plans warn when route coverage is incomplete.

When a parent includes a known module under a computed prefix, the child
report names the unreadable mount. A readable mount in another parent
still contributes its routes. A change to the child triggers the same
test fallback as an untraced change because the readable mount accounts
for only some callers.

If the only mount is `path(prefix(), include("child"))`, the child’s
`users/` pattern has no known public URL. The report names the parent
file and line in a mount warning and omits the guessed `/users` route.
Python test plans use package fallback to cover callers.
