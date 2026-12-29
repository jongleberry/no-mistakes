# `no-mistakes tests graph`

Render a test plan relationship graph.

```sh
no-mistakes tests plan vitest --changed-file src/api.mts --full-suite-threshold off --report-size-limit off --format json > plan.json
no-mistakes tests graph plan.json --format mermaid
no-mistakes tests graph plan.json --format json --out graph.json
```

Use this for review/debugging when a plan’s selected tests need a visual or
machine-readable relationship graph.

Key options: positional plan JSON path, `--format mermaid|json` (default
`mermaid`), and optional `--out`.

Node APIs: `testsGraph(options)` and `testsGraphMermaid(options)`. Pass
`collectDiagnostics("testsGraphMermaid", options)` to collect phase timings
alongside the Mermaid string. The saved plan input accepts legacy plans that
omit `changedFiles`.

JSON graph edges retain optional `detail` provenance for `resource` edges,
including their consumer file and literal call-site line. Mermaid output stays
compact and renders only the edge label.

A Markdown page that the plan names in an `unreadable-markdown` warning is an
`intermediate` node, not a `changed` one, unless the page itself changed.
