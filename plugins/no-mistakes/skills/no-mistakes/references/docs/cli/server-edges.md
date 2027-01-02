# `no-mistakes server edges`

Print server route dependency edges.

```sh
no-mistakes server edges src/server.mts --format json
```

With no roots, prints all configured route-definition and static client-call
edges. With roots and no explicit depth, prints direct edges only. A file may be
root-relative, start with `./` or `../`, or be absolute. A file that does not
exist (and is not a route filter or deleted file known to Git) is an error with
exit code 2. See [paths that do not exist](README.md#paths-that-do-not-exist).
Route nodes are
expanded from configured server roots and mounts; no framework-directory
fallback is inferred. Client-call sources honor `--filter` and configured test
exclusions; static local and imported route-helper calls are resolved from the
same prepared facts.

Configured HTTP helpers add `client-call` edges. Read each edge's `calls`
array for the source `line`, HTTP `method` and resolved `path` of every
request, including requests grouped under the same route. An unresolved URL
produces a warning. The analyzer cannot link that request to a route.
Edges from TypeScript client paths whose HTTP method or dynamic path affix
cannot be proven carry `uncertain: true` (non-TypeScript clients such as
Python, Ruby, Elixir, Go, Rust, PHP, Java, Kotlin, C#, Dart, and Swift are not
marked uncertain). Navigations (`href`, `to`,
`router.push`/`replace`/`prefetch`, and redirects) do not link to suffixed
server routes when a configured page matches with certainty; requests keep
every possible matching route.

Filters select client-call source files, not helper modules: an included client
can still resolve a static local or imported helper omitted by the filter.
Configured route roots and mounts continue to define server-route definitions.
Configured Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and .NET client
root-relative literals and literal HTTP(S) URLs on loopback hosts appear as
`client-call` edges to the matching route pattern. URLs on other hosts produce no edge.
Python f-strings, `.format()`, `.format_map()`, percent formatting,
concatenation and calls on recognized Python client objects also appear
in test files. Direct module literals keep the normal test exclusions.
Use a fixed path prefix such as `f"/users/{uid}"`. An opaque f-string such
as `f"{base}/{path}"` produces a `python-http-unresolved` warning.
Use a local variable, module constant or a literal template imported with
`from .constants import EDIT`. The planner follows straight-line `+=` and
keeps values from each `if` or `match` arm that reaches the request.
Check the URL before each call that could raise into an `except` or a
suppressing `with`. For a loop’s `else`, follow any pending `continue`
through `finally`. A write there changes the URL and a `break` skips `else`.
The planner also scans requests and file reads written after an exit,
so disabled code can still select a test. Check `python-http-unresolved`
for loop updates, opaque helpers, fixture parameters and attributes set
in another method. An unknown prefix may override an external base.
On an unverified receiver only URL-like templates warn. A leading slash,
a scheme with `://` or a leading interpolation followed by a slash qualifies.
Plain string literals on these receivers stay quiet. Keep each interpolation
in its own path segment to avoid an unresolved warning.
For an imported client, helper result or fixture parameter, make the constructor
visible in the caller to prove the receiver. Use a literal loopback HTTPX
`base_url` to retain its path prefix. An absolute URL overrides the base.
A port can vary, as in `f"http://localhost:{port}/users/{uid}"`.
Client calls can omit a `:name?` segment in a route pattern. The edge
points to the same normalized route node whether the parameter is supplied or
omitted.

Node API: `serverRouteEdges(options)`.

For a top-level `app.use("/market", auth, require("./goods"), require("./tools"))`,
check that each router module assigns its router directly to `module.exports`.
A separate middleware module can export a function that calls `next()`.
For `Cannot resolve CommonJS router export`, check for a wrapper that passes
the request and response to an imported or unknown handler. Follow factory
calls, properties and conditional choices back to their imports or `require`
calls. Trace local helpers too, including `(...args) => router(...args)`.
Each identifiable child keeps the warning under `--filter`, including a
router re-exported through a variable. When no child can be identified,
filtered queries keep the warning too. Check methods on factory results,
including awaited results, and trace renamed context fields and defaults
that can carry the request or response.
Mount the router module directly to make the prefix visible.
For `Cannot resolve CommonJS mount source`, pass a literal local module
path to `require`, including when it follows middleware.
A dynamic source can still affect a selected exported router without a
known parent. A known parent limits these warnings to traceable mounts.
Follow warnings through ancestor mounts and the specific named export
used by a wrapper. For `app.use(require("./goods"), require("./tools"))`,
both children mount at the root when the first export is a known router.
For a required path prefix, use a string literal instead. An unverified
first export leaves a prefix warning on the selected child. Check arrays
in the first argument too. A runtime path inside an array can change the
public URL of a later required router. Check nested entries for calls
such as `process.env.PREFIX.trim()`, `String(value)` and `config.get("prefix")`.
On an Express receiver, use `app.use("/api", [require("./goods"), tools])`
for inline or named requires, including nested arrays. For `app.use(log)`,
inspect the required module. An opaque factory result such as
`module.exports = morgan("dev")` can produce a router export warning.
A local function passed first as
middleware adds no prefix. Use `server routes --filter goods.js` to check
one child, including imported ancestors mounted by name. If the parent reports
`Cannot resolve CommonJS mount prefix`, check the runtime prefix before
using the local path. Use a literal or a constant string for a static path.
