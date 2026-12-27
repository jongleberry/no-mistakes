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

Filters select client-call source files, not helper modules: an included client
can still resolve a static local or imported helper omitted by the filter.
Configured route roots and mounts continue to define server-route definitions.
Configured Python, Go, Rust, Rails, PHP, Java, Kotlin, Elixir, and .NET client
root-relative literals and literal HTTP(S) URLs on loopback hosts appear as
`client-call` edges to the matching route pattern. Computed URLs and URLs
on other hosts produce no edge. Test files are excluded the same way as
other client sources.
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
Both routers inherit the first argument. A local function passed first as
middleware adds no prefix. Use `server routes --filter goods.js` to check
one child, including same-file ancestors mounted by name. If the parent reports
`Cannot resolve CommonJS mount prefix`, check the runtime prefix before
using the local path. Use a literal or a constant string for a static path.
