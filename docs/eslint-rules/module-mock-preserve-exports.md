# `no-mistakes/module-mock-preserve-exports`

## Why

An internal module mock that replaces its full export object can hide consumers
of the exports that the test did not intend to replace.

A factory in `bun:test` can drop exports through `mock.module`, `vi.mock` or
`vi.doMock`. Spreading `...await importOriginal()` from the factory parameter preserves
the real exports.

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

async function preservePayments() {
  return {
    ...(await vi.importActual("@app/payments")),
    charge: vi.fn(),
  };
}

vi.mock("@app/payments", () => preservePayments());
```

## Limits

A same-file helper function or `const` arrow/function expression is followed when every return path plainly returns or spreads the real module (including when Vitest's `importOriginal` parameter is forwarded directly). Imported helpers are not read across files; list them in `preservingHelpers` by `{ source, imported }`. A computed identifier key on a framework alias is not a method name: `const { [name]: clear } = vi` is not `vi.mock`, while `const { ["mock"]: clear } = vi` is. Another file's re-export is not visible here. `import { mock } from "./barrel.mjs"` stays unreported when `barrel.mjs` is `export { vi as mock } from "vitest"` or `export * from "vitest"`. A parameter default such as `function run({ vi } = vitest)` is not judged, because the caller can pass a different object. `.apply` with a non-literal argument list, or an argument list that contains a spread, is not rewritten. That includes a const alias of the method: `const mock = vi.mock; mock.apply(...[vi, ["react", factory]], ["./kept", factory])` is not a mock of `./kept`. A later write drops the alias: `let mock = vi.mock; mock = other; mock("./kept", factory)` is not `vi.mock`. `(0, mock)("./internal", factory)` is still that alias. `const mock = vi.mock as typeof vi.mock` is still `vi.mock`. `const mocking = vi as typeof vi` is still `vi`, including `mocking.mock.apply(mocking, ["./local", factory] as const)`. `(vi.mock as typeof vi.mock).call` is still `vi.mock.call`. A factory-less alias such as `const mock = vi.mock; mock.call(vi, "./internal")` has no factory to check.

## Related rules

- [`module-mock-boundary`](module-mock-boundary.md) decides whether an internal
  module may be mocked at all.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/module-mock-preserve-exports.md)
