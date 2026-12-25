---
section: checks
---

### `export { Name }` counts as a value and as a type

When a file declares a value and a type with the same name, `export { Name }`
exports both. Only the type counted before. Both now count, as they already did
for `export const Name` with `export type Name`:

```ts
const Status = { open: "open" } as const;
type Status = (typeof Status)[keyof typeof Status];
export { Status };
```

- [`unique-exports`](../rules/unique-exports.md) now reports a second
  `export const Status` in another file. It still reports a second
  `export type Status`.
- An exported type that is exported again under another name, such as
  `export interface Props {}` with `export { Props as ButtonProps }`, is a type
  for that rule and no longer a value. A second `type ButtonProps` is now
  reported, and a `const ButtonProps` no longer is.
- [`production-exports-only-used-by-tests`](../rules/production-exports-only-used-by-tests.md)
  no longer gives an "unresolved symbol" advisory for an import of the value. An
  import that is exported again beside a local type of the same name counts as
  production use.

Rename or consolidate a new duplicate. A `baselineRatchet` row for a finding or
advisory that is gone becomes stale.
