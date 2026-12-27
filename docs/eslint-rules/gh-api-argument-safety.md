<!-- cspell:ignore execa -->

# `no-mistakes/gh-api-argument-safety`

## Why

An endpoint query string can mix interpolated data with query syntax. Field flags
also make `gh api` default to POST unless a method is explicit. Use structured
fields and an explicit HTTP method to keep the intended request visible.

In addition to direct `execFile`/`execFileSync`/`spawn`/`spawnSync` calls and
configured wrappers, this rule follows same-file `promisify(execFile)` and
`promisify(spawn)` wrappers (including aliases), `execa`/`execaSync`, and
single-file `const` argument arrays when every reference is a plain read as the
launcher's argument.

An optional check also covers reusable arrays and unknown launchers. It treats
every array literal starting with `"api"` as GitHub CLI arguments, so enable it
only where unrelated data is unlikely to use that prefix.

## Disallowed

```ts
import { execFile } from "node:child_process";
execFile("gh", ["api", `repos/${repo}/labels?per_page=100`]);
execFile("gh", ["api", "repos/O/R/labels", "-F", "per_page=100"]);
```

## Allowed

```ts
import { execFile } from "node:child_process";
execFile("gh", ["api", "-X", "GET", `repos/${repo}/labels`, "-F", "per_page=100"]);
execFile("gh", ["api", "graphql", "-f", "query=query { viewer { login } }"]);
```

## Limits

Another file's re-export is not visible here. `import { run } from "./barrel.mjs"; run("gh", ["api", "repos/O/R/labels?per_page=100"])` stays unreported when `barrel.mjs` is `export { execFile as run } from "node:child_process"` or `export * from "node:child_process"`. A parameter default such as `function run({ execFile } = cp)` is not judged, because the caller can pass a different object. `.apply` with a non-literal argument list is not rewritten. `execFileSync["call" as const](null, "gh", argv)` and `(require as NodeRequire)("node:child_process").execFileSync(...)` are the same call. `const run = (0, execFile)` is still `execFile`. `const run = execFile<string>` is still `execFile`. `import * as cp from "node:child_process"; const child = cp; child.execFile(...)` is still `execFile`.

## Related rules

- [`gh-api-argument-safety`](../rules/gh-api-argument-safety.md) is the
  `no-mistakes check` rule for `gh api` quoting and explicit methods in shell
  scripts and workflow `run:` blocks.
- [`require-options-on-imported-call`](require-options-on-imported-call.md)
  checks configured calls for visible options properties.
- [`async-call-disposition`](async-call-disposition.md) checks promise handling.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/gh-api-argument-safety.md)
