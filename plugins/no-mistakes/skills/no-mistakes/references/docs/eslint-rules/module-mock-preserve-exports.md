# `no-mistakes/module-mock-preserve-exports`

## Options

The schema accepts an options object.

```js
{
  rules: {
    "no-mistakes/module-mock-preserve-exports": ["error", {
      internalSpecifiers: ["@app/**"],
      includePathPatterns: ["test/**"]
    }]
  }
}
```

`internalSpecifiers`, `includePathPatterns`, and `excludePathPatterns` select
applicable mocks; `baseline` provides temporary `[file, specifier]` allowances, and both values are strings.
`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
mock whose framework binding comes from a non-static `require` reports
`unanalyzable`, including `.call` and a literal-array `.apply` on that mock.
A suppression on that call silences the advisory. The same advisory covers `const api = require(moduleName).vi`, `const { vi: api } = sdk`, a cast alias `const cast = sdk as any`, and a nested binding that reuses the outer name.
See the exhaustive table in
[`eslint-plugin`](../eslint-plugin.md#rule-options).

`const { expect } = require("vitest")` is not a framework mock.
`import vt = require("vitest"); vt.vi.mock(specifier, factory)` is. `vt.vitest.mock(specifier, factory)` is that same utility.

A default import of `vitest` or `@jest/globals`, a single `const` alias, a static `vi` or `jest` member including a string or expression-free template key, an optional call, a comma callee, and a direct `.call` or literal-array `.apply` are the same framework binding.

## Fix

Spread the same module loaded through `vi.importActual`, Vitest's
`importOriginal` parameter, or `jest.requireActual`, then override only the
required export.

The rule follows direct mock calls through TypeScript assertions, non-null
assertions, and `satisfies`, including wrappers around a comma expression.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/module-mock-preserve-exports -- isolated module contract test
vi.mock("@app/payments", () => ({ charge: vi.fn() }));
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
