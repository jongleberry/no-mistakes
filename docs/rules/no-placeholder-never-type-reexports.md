# `no-placeholder-never-type-reexports`

## Why and when

An exported `never` alias can advertise a contract with no usable value.
Enable this check on public entry points so a barrel export identifies the
module that owns the placeholder.

## What it catches

The check follows named re-exports, imported bindings that are re-exported,
and `export type *` through visible modules. The finding points to the
re-export and names the module that declares the alias.

## Counterexample

```ts
// src/types.ts
export type Result = never;

// src/index.ts
export type { Result } from "./types";
```

## Valid example

```ts
// src/types.ts
export type Result = { id: string };

// src/index.ts
export type { Result } from "./types";
```

## Related rules

The ESLint companion checks placeholders declared in the current file.
[`no-placeholder-never-type-exports`](../eslint-rules/no-placeholder-never-type-exports.md)

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/no-placeholder-never-type-reexports.md).
