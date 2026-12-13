# `no-mistakes/test-no-wall-time-assertions`

## Fix

Assert the result or another observable effect of the operation. When elapsed
time is part of the contract, use fake timers and advance the clock explicitly.

## Options

The rule is disabled by default in both presets.

- `allowedPaths` defaults to `[]`. Set it to an array of globs relative to the
  ESLint working directory to exempt benchmark suites such as
  `["benchmarks/**/*.test.ts"]`.
- `unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. An
  elapsed `now()` read whose clock binding comes from a non-static `require`
  reports `unanalyzable`. A computed member such as `clock["now"]()` stays silent. A computed matcher on that unresolved clock, such as `expect(clock.now() - 0)["toBeLessThan"](200)`, stays silent too. A computed negation such as `expect(clock.now() - 0)["not"].toBeLessThan(200)` stays silent, while `.not.toBeLessThan(...)` still reports.

`import * as ph from "node:perf_hooks"`, `import ph = require("node:perf_hooks")`,
and `const { performance } = ph` are the same clock. A cast such as
`(v as typeof v).expect(Date.now() - start)` is still `expect`. A cast
`v.vi.useFakeTimers()` still exempts the whole file. `import vt from "vitest"; vt.vi.useFakeTimers()` does too. A later `vi.useFakeTimers()` also drops an earlier opaque elapsed assertion. A local fluent helper is not `expect`.

## Suppression

Use `no-mistakes-disable-file` at the top of a file,
`no-mistakes-disable-line` on an assertion, or
`no-mistakes-disable-next-line` immediately above one.

```ts
// example.test.ts
// no-mistakes-disable-next-line test-no-wall-time-assertions -- this benchmark measures real elapsed time
expect(performance.now() - start).toBeLessThan(200);
```
