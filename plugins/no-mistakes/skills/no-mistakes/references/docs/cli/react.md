# `no-mistakes react`

Analyze React component traits.

| Leaf command | Purpose |
| --- | --- |
| [`react analyze`](react-analyze.md) | Print component traits for matching files. |
| [`react check`](react-check.md) | Fail on requested React trait violations. |
| [`react usages`](react-usages.md) | Find JSX callsites, props, stories/tests, and prop types for a component. |

Shared options: `--root`, `--config`, `--format json|yml|md|paths|human`
(default `human`), and `--json`.

For `analyze`, `check` and `usages --scan` (also Node and `analyzeProject`
`targets`), quote patterns so the shell passes them unchanged. An existing
file selects just that file. A directory selects its visible source files.
A plain missing filename under a literal route directory such as `[slug]`
exits 2 or rejects the Node call. Correct the path, omit an optional missing
input, or use a genuine pattern such as `app/[ab]/page*.tsx` when zero
matches are acceptable.
