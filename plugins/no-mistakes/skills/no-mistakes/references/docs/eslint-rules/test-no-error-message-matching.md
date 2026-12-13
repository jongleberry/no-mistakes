# `no-mistakes/test-no-error-message-matching`

## Options

`unanalyzable` is `"finding"` or `"ignore"` and defaults to `"finding"`. An
assertion whose `expect` comes from a non-static `require` reports
`unanalyzable` when the compared value is an error message.
`check.call(null, err.message)` and `check.apply(null, [err.message])` report
that advisory when `check` is that unresolved expect. A `.call` spread that is not a literal array, and an `.apply` list that is not a literal array, are not that comparison. `check.call(null, ...[err.message])` still is. `require("vitest").expect.call(...[null, 42], err.message)` is not a message comparison. `check.apply(...[null, [42]], [err.message])` is not a message comparison. `check.apply(null, [...[err.message]])` still is. `check.call(null, err.message, ...extra)` and `check.apply(null, [err.message], ...extra)` still are, because the trailing spread does not replace the known message. A hole in that list, such as `check.apply(null, [err.message, ,])`, is not a message comparison. `require("vitest").expect.apply(err.message, values)` is not a message comparison. `require("vitest").expect.apply(null, [err.message])` still is. `check(...[err.message])` and `vt.expect(...[err.message])` report the advisory. `check(err.message, ...extra)` still does. `check(...extra, err.message)` and `check.call(null, ...extra, err.message)` do not.

`import vt = require("vitest")`, `const { expect } = require("@playwright/test")`,
`require("vitest").expect`, and a Vitest namespace are expect bindings.
`require("vitest").test` is a runner, so a message comparison inside that
callback is the same diagnostic. Inside a test,
`err.message === ("boom" as string)`, `(v as typeof v).expect(err.message)`,
`v.expect.apply(null, [err.message] as const)`, and `(v.expect<string>)(err.message)`
are the same message comparison.

## Fix

Assert an error class, code, status, or other contract field rather than the
message string.

An immutable captured message remains message-derived when it reaches an
assertion through a same-file `const` chain:

```ts
const captured = error.message;
const text = captured;
expect(text).toContain("user not found");
```

Capture a stable contract field at the original capture point and compare that
field's contract instead. Keep the aliases and control flow when they are still
needed:

```ts
const captured = error.code;
const code = captured;
expect(code).toBe("USER_NOT_FOUND");
```

This also repairs static-key and optional message captures, forwarded expectation
calls, and message comparisons inside tests: preserve optional access when
needed, capture `error.code` instead of `error.message`, and compare a stable code
instead of searching or comparing message text. Capturing the contract at the
same point preserves snapshot timing if the source object or binding changes
later. Remove a message capture only when it has no other uses. There is no
automatic fix because the correct error contract is application-specific.
If other code still needs the captured message, keep that capture and add a
separate code capture at the same point for the assertion. Retain initializer
side effects, forwarding receivers, other arguments, and required type wrappers.
For a receiver with side effects, such as `loadError().message`, evaluate
`loadError()` once into a local error object, then read any still-needed message
and the code from that object. Do not call the receiver expression a second time.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/test-no-error-message-matching -- localization regression explicitly owns this copy
expect(error.message).toBe("Translated error");
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`test-no-error-message-matching` or
`no-mistakes/test-no-error-message-matching`. Directive-looking string
literals do not.
