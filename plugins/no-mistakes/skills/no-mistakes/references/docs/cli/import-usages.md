# `no-mistakes import-usages`

Report direct string-literal import usages in TS/JS files.

```sh
no-mistakes import-usages --root . --filter 'src/**' --format json
no-mistakes import-usages src/index.mts --format json
```

Use this when checking package dependency declarations from actual source
imports. The report includes static imports, re-exports, dynamic `import()`,
TypeScript `import("pkg")` type references, `require()`, and
`require.resolve()`. Expression-free templates such as ``import(`./mod`)`` and
``require(`./mod`)`` count as literals. Computed `import()` / `require()` /
`require.resolve()` specifiers are omitted; use `resolve-check` when you need
those rows as `computed: true` / `unresolved`.

Usage:

```sh
no-mistakes import-usages [FILE]... [--root <PATH>] [--scan-root <PATH>]...
  [--filter <GLOB>]... [--format json|yml|md|paths|human] [--json]
```

Omitted `--format` is human when stdout is a terminal and JSON otherwise.

A `FILE` that does not exist is an error with exit code 2, except that a file
deleted in an earlier Git commit (or a missing file in a shallow or unreadable
Git repository) emits a warning in `warnings` and on stderr while answering for
the remaining files. See
[paths that do not exist](README.md#paths-that-do-not-exist).

Each `--scan-root` must name an existing directory. A missing path or file
produces an `invalid --scan-root` error instead of an empty report.

JSON output:

```json
{
  "roots": ["."],
  "files": [
    {
      "path": "src/index.mts",
      "imports": [
        {
          "specifier": "react/jsx-runtime",
          "packageName": "react",
          "kind": "static",
          "line": 1,
          "sideEffectOnly": false,
          "reExport": false
        }
      ]
    }
  ]
}
```

`packageName` is derived from the raw specifier only. Relative imports,
absolute imports, package `#imports`, Node built-ins such as `node:fs`, and
incomplete scoped names report `null`.

When an earlier Git deletion or a shallow/unreadable Git repository triggers a
warning, JSON output includes optional `"warnings": [{ "path": "...", "message":
"..." }]` (omitted when empty).

Node API: `importUsages(options)`, or `analyzeProject({ reports: [{ type:
"importUsages" }] })`.
