# `no-mistakes/no-top-level-await`

## Why

Keep asynchronous initialization out of module evaluation. Top-level `await`
suspends evaluation; importers through `export *` barrels can observe uninitialized
bindings under Bun or some bundlers. Prefer an exported async initialization
function, called explicitly by the entrypoint.

This file-local rule is opt-in in ESLint and Oxlint. It reports `await` expressions,
`for await` loops, and asynchronous resource disposal (`await using`) declarations
outside functions, including nested blocks, class heritage, and computed class
keys. Function and method bodies are allowed. It does not inspect dependency
graphs.

## Disallowed

```ts
export const settings = await loadSettings();
for await (const event of events) {
  consume(event);
}
await using handle = openHandle();
```

## Allowed

```ts
export async function initialize() {
  return await loadSettings();
}
if (import.meta.main) {
  await initialize();
}
```

## Related rules

- [`no-argv-main-guard`](no-argv-main-guard.md) checks entrypoint identity comparisons.
- [`async-call-disposition`](async-call-disposition.md) checks how promises are consumed.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-top-level-await.md)
