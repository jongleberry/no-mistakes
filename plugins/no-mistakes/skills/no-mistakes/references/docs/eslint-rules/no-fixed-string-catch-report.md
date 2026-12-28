# `no-mistakes/no-fixed-string-catch-report`

## Why

A `catch` block that reports only a fixed string like `toast.error("Failed")`
and never uses the caught error hides the failure cause from logs, error
tracking, and callers. This opt-in rule flags configured reporter calls inside
a `catch` clause when every argument is a fixed string and the caught error
binding is never read in the catch body.

## Disallowed

```ts
try {
  await run();
} catch (e) {
  toast.error("Failed");
}
```

```ts
try {
  await run();
} catch {
  toast.error("Failed", "Please retry");
}
```

## Allowed

```ts
try {
  await run();
} catch (e) {
  toast.error(e instanceof Error ? e.message : "Failed");
}
```

```ts
try {
  await run();
} catch (e) {
  toast.error("Failed");
  throw e;
}
```

```ts
try {
  await run();
} catch (e) {
  toast.error("Failed");
  const retry = () => logError(e);
  retry();
}
```

## Options

The rule is opt-in and has no built-in reporters. An omitted or empty
`reporters` array disables the rule.

```js
{
  rules: {
    "no-mistakes/no-fixed-string-catch-report": [
      "error",
      {
        reporters: [
          "toast.error",
          "*.reportError",
          { source: "@example/notify", imported: "notifyError" },
          { source: "@example/ui", imported: "toast", member: "error" },
        ],
      },
    ],
  },
}
```

- `reporters` (at most 64 entries):
  - Shorthand string (e.g. `"toast.error"` or `"*.reportError"`): static callee
    path; a leading `*` matches any receiver, and a middle `*` matches any
    single segment. At least one named segment is required, and a trailing `*`
    or empty segment is rejected at config load.
  - `{ callee, message? }`: same static callee path (`string` or `string[]`,
    at most 16 segments) with an optional custom message.
  - `{ source, imported, member?, message? }`: matches an imported binding
    (named, renamed, default, namespace member, CommonJS `require`, or
    `import = require`). Optional `member` (`string` or `string[]`, no `*`)
    matches a static member path on that imported binding.
- `message`: optional fallback report text when a reporter entry has no
  `message`.
- `checkReporterArguments` (default `false`): report a reporter call whose own
  arguments are all fixed strings, even when the catch block logs, inspects or
  rethrows the error. A call that gets the error, its message or any other value
  that is not a fixed string stays allowed. To fix a finding in this mode, pass
  the error or its message to the reporter call itself.
- `checkedPathPatterns`: limits checking to matching repo-relative paths.
- `allowedPathPatterns`: skips matching repo-relative paths.

A caught error counts as used when any read of a binding declared by
the `catch` parameter appears inside the catch body, including inside a nested
function, arrow function, hoisted function, `finally` block, or `throw`.
Overwriting the binding (such as `e = null`) does not count as using the caught
error.
Optional `catch {}` and empty destructured `catch ({})` have no binding and are
not used. Type-only references such as `type Caught = typeof e` and shadowed
inner parameters `(e) => e.message` do not count as using the caught error.

A reporter call matches when every argument is a fixed string: string literal,
template literal whose expressions are fixed strings, `+` concatenation of fixed
strings, or a single-definition non-reassigned `const` initialized to a fixed
string. Reusing the same `const` within a single concatenation or template
literal is still a fixed string; cyclic `const` references are not treated as
fixed strings. Callees are matched as written first (including `this`, `super`,
and `import.meta` roots, as well as factory or hook results such as
`const toast = makeToast()` and `const { toast } = useToast()`), and immutable
`const` aliases/destructures (such as `const showToast = toast.error` or
`const x = window.toast`) are followed as an additional match. Static computed
member keys, optional chaining (`?.`), `.call`, and literal-array `.apply` are
followed. Non-literal `.apply`, spreads, zero-argument calls, and dynamic
expressions are not reported.

Direct calls inside the catch body are checked, including code inside `if`,
loops, `try`/`finally`, and statements after `return` or `throw`. Nested
`catch` clauses are checked independently. Calls inside nested function
declarations or expressions are not treated as direct reporter calls of the
enclosing catch.

## Fix

Pass the caught error (or its details) to the reporter, log it with another
call in the catch block, inspect it, or rethrow it. There is no automatic fix.

## Limits

This is a single-file rule. Cross-file re-exports, helper functions that wrap a
reporter in another module, and dynamic member accesses on reporters are not
followed.

## Suppression

```ts
try {
  await run();
} catch (error) {
  // no-mistakes-disable-next-line no-fixed-string-catch-report -- the public toast must omit private error details
  toast.error("Failed");
}
```

`no-mistakes-disable-line`, top-of-file `no-mistakes-disable-file`, and native
`eslint-disable` comments work as well.

## Related rules

- [`no-inline-noop-promise-catch`](no-inline-noop-promise-catch.md) flags
  inline `.catch(() => {})` callbacks that ignore rejections.
- [`async-try-catch-return-await`](async-try-catch-return-await.md) keeps
  configured promise rejections inside a `try`/`catch` boundary.
