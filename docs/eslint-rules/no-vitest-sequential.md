# `no-mistakes/no-vitest-sequential`

## Why

Vitest sequential modifiers make tests depend on execution order and can mask
shared state that fails under normal parallel execution.

Bun exposes `.sequential` on `test`, `it` and `describe` from `bun:test`. The rule
checks that spelling even when the import is renamed.

## Disallowed

```ts
// users.test.ts
describe.sequential("users", () => {
  test("creates", () => {});
});
```

## Allowed

```ts
// users.test.ts
describe("users", () => {
  test("creates", () => {});
});
```

## Limits

A literal-array `.apply` forwards sequential options just like `.call`, including
`test["apply"](null, ["name", { sequential: true }, callback])` and a `const`
runner alias. An opaque argument array does not expose its options. A visible
`{ sequential: true }` argument still reports when a trailing `.call` spread
prevents full argument normalization. Rewrite
sequential registrations as parallel tests rather than hiding their options in a wrapper.

A renamed import, a namespace member, a string or expression-free template key, optional chaining, a comma callee, `Function.prototype` forwarding, and one `const` alias are the same `.sequential` call. Vitest's default import is not a runner. A type-only import, including `import type { test }` and `import { type it }`, is erased and is not a runner. A computed identifier key is not a static name. A module-scope binding named `test`, `it`, or `describe` is still a runner, including `const test = base.extend({})`, `import { baseTest as test } from "./fixtures"`, `import test from "./fx"`, `const { describe } = require("vitest")`, and a module-scope `function`, `let`, or `var`. A parameter or other nested-scope shadow, such as `function helper(suite)`, is not. `const test = createTest(); test("x", { sequential: true })` still uses the local name. `test.sequential.each(rows)(name, fn)` reports once. `const suite = v.describe; suite.sequential(...)` and `const t = test; t.sequential(...)` follow that one `const` alias.

Another file's re-export is not visible here.

```ts
import { suite } from "./barrel.mjs";
suite.sequential("hidden", () => {});
```

`barrel.mjs` may be `export { describe as suite } from "vitest"` or `export * from "vitest"`. A parameter default such as `function run({ describe } = vitest)` is not judged, because the caller can pass a different object.

A stable `let` or `var` destructure from a Vitest namespace keeps the selected
runner in module scope, including inside a top-level block. A module-scope
`const` destructure of a dynamic `require` still reports `unanalyzable` for
top-level selected exports and rest bindings when the initializer is wrapped in
a comma expression. This includes a default namespace destructure followed by
a runner member call.
An inline `require("vitest")`
must select a runner export, such as `test`. Its `default` member is a
namespace, so `require("vitest").default.test.sequential(...)` also reports.
Callee expansion stops at a function-local alias such as `const nested = test`.
A direct `const` destructure of a verified runner still reports within its scope.

## Related rules

- [`test-no-shared-state`](test-no-shared-state.md) identifies the mutable state
  that commonly motivates serial tests.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-vitest-sequential.md)
