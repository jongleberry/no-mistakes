# `no-mistakes/module-mock-boundary`

## Why

Mocking an internal module can make a test exercise a dependency graph that
production never uses. This rule limits those mocks to a declared boundary.

The boundary also covers `mock.module("./dep", factory)`, `vi.mock` and `vi.doMock` from
`bun:test`. Calling `mock(fn)` only creates a function double and leaves the module
boundary intact.

## Disallowed

```ts
// test/payments.test.ts
import { vi } from "vitest";

vi.mock("@app/payments", () => ({ charge: vi.fn() }));
```

## Allowed

```ts
// test/payments.test.ts
import { vi } from "vitest";

vi.mock("stripe", () => ({ Stripe: vi.fn() }));
```

## Limits

A computed identifier key, such as `const { [key]: mocked } = ns`, is not the export spelled by that identifier, including when a type wrapper hides the identifier (`const { [name as string]: api } = vt`). A string or expression-free template key is, including `["vi" as const]`. A member other than `vi` or `jest`, such as `(require("vitest")).expect.mock`, is not a framework mock. A computed key on a resolved `vi` or `jest` binding, such as `vi[key].mock`, stays silent. Opaque `unmock` and `doUnmock` stay quiet. `mock` and `doMock` on a non-static `require` still report `unanalyzable`, including an inline `require(moduleName).vi.mock(...)`, `const api = require(moduleName).vi`, `const { vi: api } = sdk`, a cast alias `const cast = sdk as any`, and a nested `const sdk = alias` that reuses the outer name. `let alias = sdk` does not follow that alias, while `const alias = sdk` does. `sdk.mock.call(sdk, ...["react"])` reports `unanalyzable` when `sdk` comes from a non-static `require`. A suppression on that call silences the advisory. A computed key on a resolved module, such as `const { [key]: api } = require("vitest")`, stays silent. The same holds for a method taken from a framework alias: `const { [name]: clear } = vi` is not `vi.mock`, while `const { ["mock"]: clear } = vi` is. `const mock = vi.mock as typeof vi.mock` is still `vi.mock`. `const mocking = vi as typeof vi` is still `vi`. `(vi.mock as typeof vi.mock).call` is still `vi.mock.call`.

Another file's re-export is not visible here. `import { mock } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { vi as mock } from "vitest"` or `export * from "vitest"`. `const { mock } = require("vitest")` is not a framework binding. A parameter default such as `function run({ vi } = vitest)` is not judged, because the caller can pass a different object. An `.apply` or `.call` whose argument list contains a spread is not rewritten. That includes a const alias of the method: `const mock = vi.mock; mock.apply(...[vi, ["react", factory]], ["./kept", factory])` is not a mock of `./kept`. A later write drops the alias: `let mock = vi.mock; mock = other; mock("./kept", factory)` is not `vi.mock`. `(0, mock)("./internal", factory)` is still that alias.

## Related rules

- [`module-mock-preserve-exports`](module-mock-preserve-exports.md) preserves
  the untouched exports of an allowed internal mock.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/module-mock-boundary.md)
