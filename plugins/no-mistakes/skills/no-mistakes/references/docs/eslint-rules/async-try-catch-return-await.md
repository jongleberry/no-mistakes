# `no-mistakes/async-try-catch-return-await`

## Options

- `handlers` is an array of target groups. Each group may set
  `sourceSpecifierPatterns` and `calleeNamePatterns`; values are glob or
  `/regex/` strings.

```js
{
  handlers: [
    {
      sourceSpecifierPatterns: ["@app/rate-limit"],
      calleeNamePatterns: ["/^handle.*RateLimit$/"],
    },
  ],
}
```

Same-file namespace members, a default import of the configured module, a single `const` alias, a string or expression-free template member, an optional call, a comma callee, and `.call` or a literal-array `.apply` are the same callee.

## Fix

Use `return await` when the enclosing `catch` owns the rejection. Move the
call outside the `try` when that boundary is not meant to handle it.

## Editor suggestion

For a matching return inside `try`, ESLint offers one suggestion: insert
`await` before the returned promise expression. That expression may be a call,
`new Promise`, a conditional or logical expression, or an identifier that
aliases one. Review the error-boundary intent before applying it.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/async-try-catch-return-await -- rejection is handled by the caller
return enqueueEmail(user.id);
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
