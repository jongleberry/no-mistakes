# `no-mistakes/no-placeholder-never-type-exports`

## Why

Exported `never` aliases are often placeholders that advertise an API with no
usable value and hide a missing type design.

## Disallowed

```ts
export type UserResponse = never;
```

## Allowed

```ts
export interface UserResponse {
  id: string;
}
```

## Limits

This rule checks direct exported `never` declarations and explicit type exports
of same-file `never` aliases. Other same-file aliases, interfaces, classes,
enums, and namespaces stay quiet, including declarations already exported
from the file. Ambient modules resolve declarations from their lexical scope.
The rule only reads the current file. A type defined in another module stays
quiet, because linting the defining module already reports a `never` placeholder
there. These forms are not reported:

```ts
export type { Remote } from "helpers/index";
export type * from "helpers/index";
import type { Remote } from "helpers/index";
export type { Remote };
```

`export type Local = never` remains the placeholder finding. Runtime call
aliases, static member keys, and forwarding wrappers do not apply to this
type-declaration check.

## Related rules

- [`ts-no-export-renaming`](ts-no-export-renaming.md) keeps exported value
  identities direct.
- [`no-placeholder-never-type-reexports`](../rules/no-placeholder-never-type-reexports.md)
  follows type exports across modules in Rust `check`.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-placeholder-never-type-exports.md)
