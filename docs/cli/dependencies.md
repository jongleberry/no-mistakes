# `no-mistakes dependencies`

For static workspace imports, the graph follows the importing file’s TypeScript
configuration. Without an owning configuration, workspace imports keep their
runtime targets. A package with both `main` and `module` can therefore point to
`main` in the graph while a test runner loads `module`. A declaration or
TypeScript source can also take precedence over JavaScript. In bundler mode,
`module-sync` only participates when listed in `customConditions`. Runtime
lookups such as `require.resolve` keep their Node conditions.

An unresolved Fastify prefix can hide the handler for a client request.
The `omitted-server-route` diagnostic identifies the registration and the
candidate files. The graph only shows links to known public paths.

When a computed module path could change the answer, the traversal is partial.
The `computed-import` diagnostic names the caller. The file list includes only
known edges, so an empty list with this warning cannot rule out a dependency.

Forward traversal shows which files and modules a change relies on. It helps
explain why a particular dependency appears in a project. When it reaches a
Markdown page that it cannot read, the report names the page, because everything
behind it is missing.

[Usage reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/cli/dependencies.md)

A literal import can bring a tracked JSON module in a skipped `fixtures`
folder into the result. Unreferenced neighbors stay outside the graph.
