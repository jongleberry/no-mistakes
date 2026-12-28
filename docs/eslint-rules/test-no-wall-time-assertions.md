# `no-mistakes/test-no-wall-time-assertions`

## Why

Elapsed wall time depends on machine load and scheduler delays. A test can fail
on a busy worker even when the code behaves correctly. This rule is opt-in and
is disabled by default.

The rule checks elapsed time through `expect` from `bun:test` and recognizes fake timers
enabled through its `vi` export.

## What it catches

In JavaScript and TypeScript files named `*.test.*` or `*.spec.*`, the rule
reports an `expect` assertion when either side of the subtraction comes from
`Date.now()` or `performance.now()`. It follows local `const` aliases for
clock readings and for the subtraction within the same function. It also
recognizes `performance` imported from Node's `node:perf_hooks` or `perf_hooks`.
The checked matchers are `toBeLessThan`, `toBeLessThanOrEqual`, `toBeGreaterThan`, and
`toBeGreaterThanOrEqual`, including `.not` assertions.

A call to `vi.useFakeTimers()` or `jest.useFakeTimers()` anywhere in the file
exempts the file. The rule recognizes renamed imports from Vitest and Jest and
CommonJS bindings from `require("@jest/globals")`.

## Disallowed

```ts
// example.test.ts
test("runs the job", async () => {
  const start = Date.now();
  await runJob();
  expect(Date.now() - start).toBeLessThan(200);
});
```

## Allowed

```ts
// example.test.ts
test("runs the job", async () => {
  const job = await runJob();
  expect(job.status).toBe("finished");
});
```

## Limits

- Assertions with other matchers such as `toBeCloseTo` and assertions using
  `expect.poll` fall outside the check.
- Clock readings or differences stored in object properties or `let` bindings,
  imported from another file, or captured from another function are outside
  the scope of local `const` tracking.
- Fake-timer detection exempts the whole file, even if a later test switches
  back to real timers.
- Computed matcher calls such as `expect(elapsed)["toBeLessThan"](10)` fall
  outside the matcher syntax this rule checks.

## Related rules

- [`test-no-shared-state`](test-no-shared-state.md) keeps tests isolated from one another.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-wall-time-assertions.md)
