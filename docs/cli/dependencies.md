# `no-mistakes dependencies`

An unfinished TypeScript or JavaScript edit can hide imports. The graph keeps
imports the parser recovered and names the affected file in a
`source-parse-error` diagnostic when the answer may be incomplete.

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
