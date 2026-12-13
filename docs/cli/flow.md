# `no-mistakes flow`

Print a compact dependency or dependent flow around one file or exported symbol.

Targets use the same `file#symbol` syntax as dependency graph commands. The
report includes the target node, visited nodes, and canonical dependency edges.

The Node API exports `TraversalDirection` for this selector.

Node API: `flow(options)`.
