# `no-mistakes server edges`

Route edges show how server registrations connect to source files. These links
explain why a particular route is affected.

A top-level `app.use("/market", require("./goods"))` mounts the router
identified by `module.exports = goods`. Its `/bolts` registration contributes
`/market/bolts`. If the export cannot be identified, the route inventory
warns at the mount without assigning its prefix to an arbitrary router.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-edges.md)

Selecting only a child route file preserves the ancestor prefixes that
determine its paths. The selected file can still receive a warning about
an unresolved mount in a parent file.

### Sibling repositories

A single inventory covers the analysis root. A repository outside that
inventory cannot supply route or import evidence. Reporting the path as an
error prevents an incomplete inventory from looking like proof that no
clients call a route. A shared root lets server edges connect client calls
in one repository to routes in another.

See the [sibling repository setup](../../plugins/no-mistakes/skills/no-mistakes/references/monorepo-resolution.md).
