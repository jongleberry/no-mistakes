# `no-mistakes server edges`

Route edges show how server registrations connect to source files. These links
explain why a particular route is affected.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/server-edges.md)

### Sibling repositories

A single inventory covers the analysis root. A repository cannot supply
route or import evidence when it sits outside that inventory. Put the config
in the common parent of `api`, `client` and `consumer` and use that parent as
the root. Language directories and project roots are relative to it.

```yaml
tests:
  go: { modules: [client, consumer] }
  python: { packages: [api] }
```

With project routes configured under this same root, server edges can connect
client calls in one repository to routes in another.
