# `no-mistakes import-usages`

Report direct string-literal import usages in TS/JS files.

Omitted `--format` is human when stdout is a terminal and JSON otherwise.

`packageName` is derived from the raw specifier only. Relative imports,
absolute imports, package `#imports`, Node built-ins such as `node:fs`, and
incomplete scoped names report `null`.

Node API: `importUsages(options)`, or `analyzeProject({ reports: [{ type:
"importUsages" }] })`.
