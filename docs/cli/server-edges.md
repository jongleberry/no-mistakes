# `no-mistakes server edges`

Route edges show how server registrations connect to source files. These links
explain why a particular route is affected.

A top-level `app.use("/market", require("./goods"))` mounts the router
identified by `module.exports = goods`. Its `/bolts` registration contributes
`/market/bolts`. Middleware can appear before or between routers. In
`app.use("/market", auth, require("./goods"), require("./tools"))`, both
routers inherit `/market`. A function declared in the file and passed first
as middleware adds no prefix. A local module that exports a plain function
can supply middleware alongside a router without a router export warning.
If the export cannot be identified, the route inventory
warns at the mount without assigning its prefix to an arbitrary router.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-edges.md)

Selecting only a child route file preserves the ancestor prefixes that
determine its paths, including a parent router mounted by name. When a
prefix depends on a runtime value, the query keeps the warning at the
parent call so the child’s local path does not look like a verified URL.
