# `no-mistakes/module-mock-boundary`

## Options

The schema accepts an options object.

```js
{
  rules: {
    "no-mistakes/module-mock-boundary": ["error", {
      internalSpecifiers: ["@app/**"],
      includePathPatterns: ["test/**"]
    }]
  }
}
```

`internalSpecifiers` identifies internal specifier patterns;
`includePathPatterns` and `excludePathPatterns` scope files;
`requireLiteralSpecifiers` defaults to `true`; and `baseline` records
temporary `[file, specifier, count]` allowances. The file and specifier are
strings, and the count is a number. `integrationExports` permits
tagged integration exports, with its `specifiers`, `specifierPrefix`,
`extensions`, `sourcePathTemplates`, `reexportExtensions`, and `markerRegex`
controls.
`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
mock whose `vitest` or `@jest/globals` binding comes from a non-static
`require` reports `unanalyzable`. A type-only or non-external `import =` is
not that binding. `import local = require("./dep")` is not a framework mock. An identifier alias of the non-static `require`, and `.call`
or a literal-array `.apply` on its `mock` or `doMock`, report `unanalyzable`
instead of a boundary finding. See the exhaustive table in
[`eslint-plugin`](../eslint-plugin.md#rule-options).

`const { expect } = require("vitest")` is not a framework mock.
`import vt = require("vitest")` and `const vt = require("vitest")` followed by
`vt.vi.mock` are the same framework binding as `import { vi } from "vitest"`.
An inline `require("vitest").vi.mock("./dep")`, `require("vitest").vitest.mock("./dep")`, and `require("@jest/globals").jest.mock("./dep")` are that same binding. `const { vitest: api } = require("vitest")` and `import { vitest } from "vitest"` are too. `require("vitest").expect.mock` and `require("vitest").mock` are not.

A default import of `vitest` or `@jest/globals`, a single `const` alias, a static `vi` or `jest` member including a string or expression-free template key, an optional call, and a comma callee are the same framework binding.

## Fix

Use the real internal module, mock an external leaf, or make a narrowly tagged
integration override that preserves the real module. Keep any baseline entry
temporary; stale entries are reported.

The rule follows direct mock calls through TypeScript assertions, non-null
assertions, and `satisfies`, including wrappers around a comma expression.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/module-mock-boundary -- migration test needs this legacy internal mock
vi.mock("@app/payments", () => ({ charge: vi.fn() }));
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not. A line or next-line directive still
counts that call toward a `baseline` entry, including a line directive on the
first line. It does not hide a stale baseline reported for the file.
