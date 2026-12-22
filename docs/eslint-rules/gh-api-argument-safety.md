# `no-mistakes/gh-api-argument-safety`

## Why

An endpoint query string can mix interpolated data with query syntax. Field flags
also make `gh api` default to POST unless a method is explicit. Use structured
fields and an explicit HTTP method to keep the intended request visible.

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
  cross-file `no-mistakes check` rule that also follows imported wrappers,
  configured `{ module, export }` wrappers, and shell/workflow `gh api` quoting.
- [`require-options-on-imported-call`](require-options-on-imported-call.md)
  checks configured calls for visible options properties.
- [`async-call-disposition`](async-call-disposition.md) checks promise handling.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/gh-api-argument-safety.md)
