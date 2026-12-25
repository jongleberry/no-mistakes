---
section: migration
---

### `react usages` no longer follows type-only re-exports

[`react usages`](../cli/react-usages.md) no longer follows
`export type { X } from`, `export type * from`, or an `import type` binding that
is exported again. A story or test that reaches a component only through one of
them is no longer listed. A type-only export no longer hides a later
`export * from` of the same name, so callsites behind it are now found.

[`require-storybook-stories`](../rules/require-storybook-stories.md) now treats
`import * as Panel from "./Panel"; export { Panel }` like
`export * as Panel from "./Panel"`. A `baselineRatchet` row or disable comment
for a component that is now covered that way can become stale or unused.

`exports-of`, `symbols` and `dead-exports` now have two rows for a name when
`export { Name }` exports a value and a type, as they already had for
`export const Name` with `export type Name`.
