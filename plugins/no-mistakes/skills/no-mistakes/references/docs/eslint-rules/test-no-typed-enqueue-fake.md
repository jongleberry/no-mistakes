# `no-mistakes/test-no-typed-enqueue-fake`

## Fix

Give the fake an explicit argument tuple and return type, or call the real
enqueue function with a mocked queue and assert the queue arguments. There is
no autofix because the expected test contract must be chosen by the author.

## Options

Add the rule to your [ESLint or Oxlint config](../eslint-plugin.md). Select
test files with your linter's `files` globs and use a TypeScript parser in ESLint.

- `singleExportPattern` is a regular expression string matched against the
  export name, including `default` for a default import.
- `moduleGlobs` selects literal import specifiers, such as `./queue` or
  `./queues/**`. When both selectors are supplied, the module and export must
  both match. With neither selector, the rule reports nothing.
- `unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
  `vi.mocked` or `vi.fn` whose target comes from a non-static `require`
  reports `unanalyzable`.

`const vt = require("vitest"); const jobs = require("@example/jobs"); vt.vi.mocked(jobs.enqueue)`,
a renamed `vi` and `enqueue`, and `import vt = require("vitest")` with
`import jobs = require("@example/jobs")` are the same fake.
`(vi.mocked as typeof vi.mocked)(enqueueJob)`, `(vi as typeof vi).mocked(enqueueJob)`,
and `(vi.fn<typeof enqueueJob>)()` are too. A type-only `import type * as V from "vitest"` still recognizes `V.MockedFunction<typeof enqueue>`. A computed key such as `{ ["enqueueTask"]: name }` is not that export. `vi.fn<typeof jobs.enqueue>()` reports `unanalyzable` when `jobs` comes from a non-static `require`, and a suppression on that call silences it. A reassigned destructured `enqueue` or `vi` is not the original binding. `import type * as jobs` resolves `typeof jobs.enqueue`. `(vi.fn<typeof enqueue> as typeof vi.fn)()` keeps that type argument. `const V = require("vitest"); const { vi } = V` is still `vi`. `const V = require(spec); const { vi } = V` reports `unanalyzable` when `spec` is not a static string. `const vi = require("vitest").vi` and `const bound = V.vi` are too. `require("vitest").vi.mocked(enqueue)` is that fake. `const vi = require("vitest")["vi"]` is not. `vi.fn<(...args: Parameters<typeof jobs.enqueue>) => void>()` reports `unanalyzable` when `jobs` comes from a non-static `require`. A local `type Parameters<T>` is not that utility, so the same type stays quiet. `const enqueue = require("@example/jobs").enqueue` keeps the export name `enqueue`. `const enq = require("@example/jobs")["enqueue"]; vi.mocked(enq)` is not that fake. `vi.mocked(require("@example/jobs")["enqueue"])` is not either. `vi.mocked(require(spec)["enqueue"])` stays quiet, while `vi.mocked(require(spec).enqueue)` still reports `unanalyzable`. `jobs.send` stays quiet when `singleExportPattern` does not match `send`, including that same non-static require. `vi.mocked(require("@example/jobs").enqueue)` is that fake. `const { vi } = require(spec)` and `require(spec).vi.fn<typeof enqueue>()` report `unanalyzable` when `spec` is not a static string. `const V = require(spec); V.vi.fn<typeof V.enqueue>()` reports `unanalyzable` too. `vi.fn<typeof jobs.group.enqueue>()` stays quiet, because that qualified name stops at `group`. A bare `vi.fn()` from that require stays quiet. `let { enqueue } = require(spec); vi.mocked(enqueue)` reports `unanalyzable` when `spec` is not a static string. A later write of that binding does not. `vi["mocked"](enqueue)` is not that fake. `vi.fn<(callback: typeof jobs.enqueue) => void>()` stays quiet when `jobs` comes from a non-static `require`, because that parameter is not `Parameters<typeof …>`. `import { default as V } from "vitest"` is that namespace, so `V.vi.mocked(enqueue)` is that fake. `import { test as V } from "vitest"` is not, so `V.vi.mocked(enqueue)` stays quiet.

```js
{
  files: ["**/*.test.ts"],
  rules: {
    "no-mistakes/test-no-typed-enqueue-fake": [
      "error",
      { singleExportPattern: "^enqueue[A-Z]", moduleGlobs: ["./queue"] },
    ],
  },
}
```

## Suppression

Use `no-mistakes-disable-file` at the top of a file,
`no-mistakes-disable-line` on a call, or `no-mistakes-disable-next-line`
immediately above one.

```ts
// no-mistakes-disable-next-line test-no-typed-enqueue-fake -- the adapter test shares the production signature intentionally
const enqueue = vi.fn<typeof enqueueEmail>();
```
