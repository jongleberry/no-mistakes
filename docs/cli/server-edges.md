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

A single inventory covers the analysis root. A repository cannot supply
route or import evidence when it sits outside that inventory. Put the config
in the common parent of `api`, `client` and `consumer` and use that parent as
the root. Language directories are relative to it.

```yaml
tests:
  go: { modules: [client, consumer] }
  python: { packages: [api] }
```

With project routes configured under this same root, server edges can connect
client calls in one repository to routes in another.
