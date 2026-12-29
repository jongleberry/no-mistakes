# `no-placeholder-never-type-reexports`

## Why and when

An exported `never` alias can advertise a contract with no usable value.
Enable this check on public entry points so a barrel export identifies the
module that owns the placeholder.

```yaml
rules:
  - rule: no-placeholder-never-type-reexports
    scope: repository
    include: ["src/index.ts"]
```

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

## Fix

Define the contract in the declaring module or remove the temporary export.
Point unresolved exports at a visible module with an explicit type declaration.

## Options, limits and defaults

The rule is opt-in. Common scope and path options select the exporting files.
The shared import graph supplies their dependencies, including declarations
outside the finding scope. Unresolved explicitly typed re-exports and selected
files with missing analysis facts use `options.unanalyzable`. It defaults to
`advise` and accepts `report` or `ignore`. Repository-level `unanalyzable`
supplies a shared setting.

The check detects aliases declared directly as `never`, including
parenthesized forms. It inspects declarations from the project graph and
leaves external package declarations outside its scope. Computed types,
including conditional types, require the TypeScript compiler.

## Suppression

Use `no-mistakes-disable-line no-placeholder-never-type-reexports` on the
export statement, `no-mistakes-disable-next-line` on the preceding line, or
`no-mistakes-disable-file` for the exporting file.

## Analysis

### Effort

Runs at `max` only. Configuring `effort: low` is accepted: `check` emits an analysis warning (requested effort low; effective effort max because this rule has no low implementation) and runs the rule at `max`.

## Related rules

The ESLint companion checks placeholders declared in the current file.
