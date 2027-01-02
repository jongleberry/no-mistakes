# `no-mistakes server edges`

Route edges show how server registrations connect to source files. These links
explain why a particular route is affected.

A top-level `app.use("/market", require("./goods"))` mounts the router
identified by `module.exports = goods`. Its `/bolts` registration contributes
`/market/bolts`. Middleware can appear before or between routers. In
`app.use("/market", auth, require("./goods"), require("./tools"))`, both
routers inherit `/market`. A function declared in the file and passed first
as middleware adds no prefix. A middleware module that only calls `next()`
produces no warning. With `app.use(require("./goods"), require("./tools"))`
both routers mount at the root. A local variable holding a required router
can also supply the child, as in `app.use("/api", api)`. Nested handler
arrays retain that prefix for both inline and named requires.

A required module in first position can supply a path. Only a verified
router or middleware allows later children to mount without a prefix.
With `app.use(require("./prefix"), require("./goods"))`, an unverified
first export produces `Cannot resolve CommonJS mount prefix` even when
filtering to `goods.js`. The same warning applies to a possible path array
such as `[process.env.PREFIX.trim()]` or `[require("./prefix")]`. A path
builder or a lookup such as `config.get("prefix")` can also supply a path
inside a nested array. Middleware such as `[cors()]` adds no prefix. Use a literal path to establish the mount.

First-position, named and array requires need an Express receiver.
Plugin registration such as `passport.use(require("./strategy"))` stays
quiet. On an Express app, `app.use(log)` can still warn about an unresolved
router export when the required module exports a factory result such as
`morgan("dev")`. Its return value could be middleware or a router.

The inventory warns at the mount when a module exports a function and
registers routes or mounts of its own. It also warns when the exported
function passes its request and response to a handler from another module
or one whose origin is unknown. For example, calling a router built with
`require("./goods")()` or selected from `require("./goods").router` leaves
the prefix unverified. A query for `goods.js` alone shows `/bolts` with the
warning when the wrapper can be traced to that file. If a conditional picks
between two routers, either child query keeps the warning. A variable that
re-exports a required router also connects the warning to that child.

A method on the request or response itself can be ordinary middleware.
A method on the result of `pickRouter(req)` can dispatch to another router.
When the wrapper passes both HTTP objects and the target is unknown,
filtered queries keep the warning because the inventory cannot rule out
the selected child. The warning does not establish a mount prefix.

The inventory follows local helpers that receive the request and response,
including calls that spread a rest parameter. A helper that answers the
request or only calls `next()` needs no warning. A recursive cycle or a
helper whose body is unavailable leaves the mount unverified.

A dynamic module name in `require(moduleName)` also triggers a warning,
even after middleware. A child filter retains this warning for an exported
CommonJS router without a known mount. The same limit applies to the
unknown branch of a wrapper with a known alternative. A traceable warning
follows the selected router through its ancestors and only the named
exports the wrapper uses. For example, selecting `goods.js` keeps a warning
on an outer prefix above `api.use("/v1", require("./goods"))`. A sibling
exported by the same barrel does not inherit that warning.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-edges.md)

Selecting only a child route file preserves the ancestor prefixes that
determine its paths, including a router mounted by name in the same file. When a
prefix depends on a runtime value, the query keeps the warning at the
parent call so the child’s local path does not look like a verified URL.

Python test and application clients can both reach a server route. For
example, `httpx.get(f"/items/{item_id}?page={page}")` links to the FastAPI
route `/items/{item_id}`. The query does not affect routing. A call to
`https://other.example/items/42` creates no local edge. The same holds for
a relative request on an HTTPX client with an external `base_url`. With
`base_url="http://localhost:8000/api/v1"`, the path `/items/42` instead
reaches `/api/v1/items/{item_id}`. Python `.format()`, `.format_map()`, `%`, `+` and `+=` expressions
retain candidate edges when a value is unknown. For example,
`"/items/%s" % key` can also reach a fixed route such as `/items/latest`.

A test that assigns `url = "/items/42"` before `requests.get(url)` reaches
the same route as an inline call. Templates may come from a relative
import. An unknown prefix can override even an external client base, so
the plan warns when it cannot establish the destination.

A URL assigned before an early exit can still reach a request in a
handler or a `finally` block. For example, a `return` inside a `try` runs
its `finally` block but skips the next request after the block. If a call
before the return raises, a handler can still use the URL at that call.

A loop keeps the incoming URL on a path that skips an assignment. A
`continue` can lead to the loop’s `else` clause with the URL assigned by
`finally`. If that cleanup breaks out of the loop instead, `else` never runs.

### Sibling repositories

A single inventory covers the analysis root. A repository outside that
inventory cannot supply route or import evidence. Reporting the path as an
error prevents an incomplete inventory from looking like proof that no
clients call a route. A shared root lets server edges connect client calls
in one repository to routes in another.

See the [sibling repository setup](../../plugins/no-mistakes/skills/no-mistakes/references/monorepo-resolution.md).

Configured HTTP helpers contribute `client-call` edges. Their `calls`
array preserves each request's line, method and resolved path even when
multiple requests share one normalized route. An unresolved helper URL
leaves a diagnostic instead of a guessed route. Edges from TypeScript client
paths whose HTTP method or dynamic path affix cannot be proven carry
`uncertain: true` (non-TypeScript clients such as Python, Ruby, Elixir, Go,
Rust, PHP, Java, Kotlin, C#, Dart, and Swift are not marked uncertain).
Navigations (`href`, `to`, `router.push`/`replace`/`prefetch`, and redirects)
do not link to suffixed server routes when a configured page matches with
certainty; requests keep every possible matching route.
