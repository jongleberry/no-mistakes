# Graph Commands

`dependencies` and `dependents` query the canonical dependency graph. They share
root, tsconfig, depth, relationship, test, module, and output filters. Omitted
`--format` is human when stdout is a terminal and JSON otherwise.
The deprecated [`related`](related.md) alias remains compatible with `dependents`.

When `--tsconfig` is omitted, graph commands select the config that owns each
importing file among the discovered configs; otherwise the root tsconfig. A
nested tsconfig that is not referenced and sits outside the workspace and
runner roots is not in that catalog. This lets package-local aliases remain
isolated while a traversal crosses workspace projects.

| Need | Command |
| --- | --- |
| What this file imports | [`dependencies`](dependencies.md) |
| What this file affects | [`dependents`](dependents.md) |

`workflow` adds canonical GitHub Actions edges: workflow file -> virtual job ->
virtual step, `needs`, local `uses`, literal `run:` targets, and same-run
artifact producers/consumers. Workflow virtual IDs are
`workflow.yml#job:<job>` and `workflow.yml#job:<job>/step:<zero-based-index>`.
`all` includes workflow edges. `ci` remains the legacy, narrow workflow-file ->
Rust-binary Cargo-invocation edge; it does not imply `workflow`.

Workflow resolution is deliberately static and local. Literal commands and
package scripts resolve using workflow/job/step working-directory defaults;
dynamic shell constructs, remote `uses`, `workflow_run`, and paths outside the
tracked graph are skipped. See [Graph edges](../graph-edges.md) for the exact
filter bridge mapping and command-resolution limits.
