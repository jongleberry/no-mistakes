# `no-mistakes server edges`

Route edges show how server registrations connect to source files. These links
explain why a particular route is affected.

A top-level `app.use("/market", require("./goods"))` mounts the router
identified by `module.exports = goods`. Its `/bolts` registration contributes
`/market/bolts`. Middleware can appear before or between routers. In
`app.use("/market", auth, require("./goods"), require("./tools"))`, both
routers inherit `/market`. A function declared in the file and passed first
as middleware adds no prefix. A local function export counts as middleware
only when the module registers no routes or mounts. A function that wraps
a router leaves the router export unresolved. The inventory warns at the
mount and keeps the local paths. It also warns when the module name in
`require(moduleName)` is dynamic, even after middleware.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-edges.md)

Selecting only a child route file preserves the ancestor prefixes that
determine its paths, including a router mounted by name in the same file. When a
prefix depends on a runtime value, the query keeps the warning at the
parent call so the child’s local path does not look like a verified URL.
