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
`client-call` edges to the matching route pattern. URLs on other hosts produce no edge.
Python f-strings and calls on recognized Python client objects also appear
in test files. Direct module literals keep the normal test exclusions.
Use a fixed path prefix such as `f"/users/{uid}"`. An opaque f-string such
as `f"{base}/{path}"` produces a `python-http-unresolved` warning.
On an unverified receiver only URL-like f-strings warn. A leading slash,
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

For a top-level `app.use("/market", require("./goods"))`, check that the
child assigns its router directly to `module.exports`. Inspect the warnings
from `server routes` if the mount cannot be resolved.
