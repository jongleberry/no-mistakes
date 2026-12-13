# `no-mistakes/test-no-delayed-rejects`

## Options

`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. A
`.rejects` matcher whose `expect` comes from a non-static `require` reports
`unanalyzable`. A computed identifier property, such as `check(promise)[rejects]`,
is not that matcher. A static computed key is still that matcher, including
`check(promise)["rejects"]` and an expression-free template key. A suppression directive on `.rejects` silences the advisory.

`const { expect } = require("vitest")`, an `expect` alias, `vt.expect` from
`require("vitest")`, and `import vt = require("vitest")` are the same expect.
`(expect(promise).rejects as any).toThrow()` is still that matcher. An
immediate `(promise.catch as typeof promise.catch)(() => {})` still counts as
observing the rejection.

## Fix

There is no autofix. Attach a rejection handler to the original promise or any
proven alias before the first coordination await, then assert its captured value
after coordination. A `for await` loop,
an async-generator `yield`, and asynchronous disposal when an `await using`
scope exits are also intervening suspensions. Do not store an un-awaited
`expect(...).rejects` matcher promise; the test runner's `valid-expect` rule
owns that separate error.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/test-no-delayed-rejects -- operation cannot reject before this barrier
await expect(update).rejects.toThrow();
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`test-no-delayed-rejects` or `no-mistakes/test-no-delayed-rejects`.
Directive-looking string literals do not.
