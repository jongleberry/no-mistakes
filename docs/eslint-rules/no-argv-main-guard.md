# `no-mistakes/no-argv-main-guard`

<!-- cspell:ignore realpath -->

## Why

Node can resolve the main module through a symlink while `process.argv[1]` keeps
the invocation spelling. A comparison with the current module's path can then
silently skip the entrypoint. Prefer the runtime's main-module identity.

## Disallowed

```ts
import { fileURLToPath } from "node:url";
if (process.argv[1] === fileURLToPath(import.meta.url)) main();
const invoked = process.argv.at(1);
if (invoked !== import.meta.filename) return;
if (import.meta.url === `file://${process.argv[1]}`) main();
if (import.meta.url === "file://" + process.argv[1]) main();
if (import.meta.url === `file://${process.argv[1]}`.toString()) main();
if (import.meta.url === String(`file://${process.argv[1]}`)) main();
if (import.meta.url === new URL(`file://${process.argv[1]}`).href) main();
if (import.meta.url === new URL(`file://${process.argv[1]}`).toString()) main();
if (import.meta.url === "file://".concat(process.argv[1])) main();
if (import.meta.url === `${"file://"}${process.argv[1]}`) main();
if (import.meta.url === `file://${process.argv[1]}` + "") main();
if (import.meta.url === `file://${process.argv[1] ?? ""}`) main();
if (import.meta.url === `file:///${process.argv[1]}`) main();
if (import.meta.url === `FILE://${process.argv[1]}`) main();
```

## Allowed

```ts
if (import.meta.main) main();
export function start(isMain = import.meta.main) {
  if (isMain) main();
}
const argument = process.argv[2];
```

## Limits

Another file's re-export is not visible here. `import { toPath } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { fileURLToPath as toPath } from "node:url"` or `export * from "node:url"`. A parameter default such as `function run({ argv } = process)` is not judged, because the caller can pass a different object.

## Related rules

- [`async-call-disposition`](async-call-disposition.md) classifies imported calls
  through the same scope-aware binding machinery.
- [`ts-no-const-aliases`](ts-no-const-aliases.md) prevents aliases that obscure
  direct source relationships.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-argv-main-guard.md)
