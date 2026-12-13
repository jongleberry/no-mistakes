# `no-mistakes/ts-no-export-renaming`

## Why

Value-export renames create an extra symbol identity that obscures callers and
weakens structural code search.

## Disallowed

```ts
const createUser = () => {};
export { createUser as makeUser };
export import makeUser = createUser;
exports.makeUser = createUser;
module.exports.makeUser = createUser;
```

## Allowed

```ts
export const createUser = () => {};
export * from "./accounts";
declare function createUser(): void;
export import createUser = createUser;
exports.createUser = createUser;
```

## Limits

This rule checks value-export syntax, including explicit cross-file renames
such as `export { read as other } from "./db"`. It does not inspect the target
module: `export * from "./accounts"` supplies no rename to judge. Type-only exports,
such as `export type { Input as OtherInput } from "./types"`, remain allowed;
call aliases, member keys, and forwarding wrappers are outside this rule.

`export import makeUser = createUser` is a rename when the names differ. The
same name stays quiet. `exports.makeUser = createUser` and
`module.exports.makeUser = createUser` are the same rename when `exports` and
`module` are the CommonJS bindings, not locals. A qualified name, a call, a
`require()` module reference, or a computed name that is not a string is not
one identifier, so it is `unanalyzable` instead of a silent pass. Assigning
`module.exports` itself is not a named rename.

## Related rules

- [`ts-no-function-aliases`](ts-no-function-aliases.md) rejects implementation
  wrappers that create the same indirection.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/ts-no-export-renaming.md)
