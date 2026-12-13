# `no-mistakes tests graph`

Render a test plan relationship graph.

Node APIs: `testsGraph(options)` and `testsGraphMermaid(options)`. Pass
`collectDiagnostics("testsGraphMermaid", options)` to collect phase timings
alongside the Mermaid string. The saved plan input accepts legacy plans that
omit `changedFiles`.

JSON graph edges retain optional `detail` provenance for `resource` edges,
including their consumer file and literal call-site line. Mermaid output stays
compact and renders only the edge label.
