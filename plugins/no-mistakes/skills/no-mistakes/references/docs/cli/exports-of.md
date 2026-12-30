# `no-mistakes exports-of`

List a file's named exports and who imports each one.

```sh
no-mistakes exports-of src/components/Tabs.tsx --format json
no-mistakes exports-of src/components/Tabs.tsx --no-importers --format json
```

Use this to see a file's public API alongside the consumers of each export in a
single call. The export list is parsed from the target file; the per-export
`importers` come from one reverse import scan (no full graph build).

`--no-importers` skips the reverse scan and returns only the export list
(instant). Re-exports include their resolved source as `resolved`, applying the
importing config's `compilerOptions.customConditions` when its effective
resolution mode is `bundler`, `Node16`, or `NodeNext` (including TypeScript 6
defaults, inheritance, replacement, and clearing with `null` or `[]`). A
malformed `customConditions` value counts as unset while the rest of the config
still applies. A runtime namespace import (`import * as ns`) is listed for
every export. A type-only namespace import (`import type * as ns`) is listed
only for the members read, such as `ns.Color`, unless the code uses the
whole namespace (`typeof ns`), which counts every export.

An export's `importers` list also holds files that load the module with `import()`, a
whole-module `require()`, `import.meta.glob` or an inline `import("./x")` type, by the same rules as
[`dead-exports`](dead-exports.md).

For just the export/import symbol list without consumers, use
[`symbols`](symbols.md).

Key options: `--root`, `--tsconfig`, `--no-importers`, `--format`, and `--json`.
Omitted `--format` is human when stdout is a terminal and JSON otherwise.

Node API: `exportsOf(options)`.

The reverse scan adds `partial` and `incompleteFiles` to structured output.
Each incomplete file reports a root-relative `file`, a `reason`
(`operational-error`, `parse-error`, `component-resource-gap`, `missing-facts`, `missing-symbols`,
`computed-created-require`, `computed-import`, `unresolved-glob`,
`jsdoc-import`, or `incomplete-cjs-exports`), and a `message`. The
list covers the prepared
TS/JS candidate inventory: a failed file
may contain an import that cannot be recovered, so its relevance can be unknown.
Recovered imports may still contribute results when a parser diagnostic exists.
`partial: false` means no recorded collection gaps; it does not guarantee that
all runtime references or unsupported syntax were resolved. When `partial` is
true, treat empty lists and zero counts as known results, not proof of absence.
Human output prints the same warnings. `--format paths` retains the path list
without diagnostics; use JSON before making decisions that depend on absence.

With `--no-importers`, these reverse-scan fields are omitted.
