# `no-mistakes dependencies`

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
