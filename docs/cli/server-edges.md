# `no-mistakes server edges`

Route edges show how server registrations connect to source files. These links
explain why a particular route is affected.

A top-level `app.use("/market", require("./goods"))` mounts the router
identified by `module.exports = goods`. Its `/bolts` registration contributes
`/market/bolts`. Middleware can appear before or between routers. In
`app.use("/market", auth, require("./goods"), require("./tools"))`, both
routers inherit `/market`. A function declared in the file and passed first
as middleware adds no prefix. A middleware module that only calls `next()`
produces no warning.

The inventory warns at the mount when a module exports a function and
registers routes or mounts of its own. It also warns when the exported
function passes its request and response to an imported router. For example,
a wrapper that calls `require("./goods")(req, res, next)` leaves the prefix
unverified. Even a query for `goods.js` alone shows `/bolts` with the warning.
A dynamic module name in `require(moduleName)` also triggers a warning,
even after middleware.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-edges.md)

Selecting only a child route file preserves the ancestor prefixes that
determine its paths, including a router mounted by name in the same file. When a
prefix depends on a runtime value, the query keeps the warning at the
parent call so the child’s local path does not look like a verified URL.
