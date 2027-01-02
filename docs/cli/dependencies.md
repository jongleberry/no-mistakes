# `no-mistakes dependencies`

A `playwright-navigation-limit` diagnostic names a spec that may open more
pages than the graph shows. It appears when the query starts at or reaches
that spec before output filters and the traversal includes `route-test` edges.

A root still listed in the Git index or `HEAD` but absent from the working
tree gets a `missing-traversal-root` diagnostic. This can happen after a
deletion, a staged rename or a sparse checkout. Only resolved edges count,
so an empty `files` list cannot rule out dependencies.

A workspace value import can reach two files. The TypeScript target supplies
the compiler's view of the package, and the runtime entry supplies the code
that executes. For example, a package with both `main` and `module` can expose
both paths. A type-only import follows only its type target. Without an owning
configuration, workspace imports keep their runtime targets.

File entries add `roles` (`compiler`, `runtime`, or both) to label which view
reached the file without changing `via`.
An import used only as a type keeps the compiler role. It also has a runtime
role if the emit settings preserve the import.

File entries in JSON and YAML also carry `uncertain: true` when every shortest
path to that file crosses an uncertain TypeScript client route or HTTP match
(omitted when false; non-TypeScript clients are not marked uncertain).

When TypeScript selects a sibling `.d.ts` for a local `.js` import, the
declaration gets its own compiler edge. The JavaScript edge has only the
runtime role, or no role if TypeScript erases the import. JSON imports get
the compiler role only when the importer enables `resolveJsonModule`.
All output formats of `dependencies` and `dependents` follow the sibling
declaration edge. JSON and YAML also show the role labels. Even in
an `analyzeProject` batch with `dependencies`, `check` follows the original
import graph.

A plain `require()` in TypeScript and calls through a `createRequire` loader
are runtime references only. TypeScript also resolves `import x = require(...)`
and ordinary `require()` calls in JavaScript.
A runtime role can also mean a path reference such as `require.resolve()`.

Node10 ignores `exports` and still uses `typesVersions` for package roots and
subpaths. In bundler mode TypeScript selects `module-sync` only when listed in
`customConditions`. The runtime can independently select that branch.

An unfinished TypeScript or JavaScript edit can hide a dependency even in
a query limited to workspace links, route imports, or React renders. The
ordinary import graph keeps recovered imports. Route-import traversal skips
files with syntax errors, even when the parser recovered an import. A
`source-parse-error` diagnostic names the affected file when the selected
relationships rely on its source.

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
