# `no-mistakes/react-no-use-promise-resolve`

## Options

`unanalyzable` is `"finding"` or `"ignore"`. It defaults to `"finding"`. A call
that looks like `use(Promise.resolve(...))` whose `use` import cannot be
resolved reports `unanalyzable` instead of passing silently. `"ignore"` drops
only that uncertain report.

## Fix

Use the value directly, await outside render where appropriate, or pass the
real asynchronous promise to `React.use`. Choose the rewrite that matches the
actual operand; the rule does not autofix by removing `Promise.resolve`.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/react-no-use-promise-resolve -- framework compatibility probe
const value = React.use(Promise.resolve(initialValue));
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`react-no-use-promise-resolve` or `no-mistakes/react-no-use-promise-resolve`.
Directive-looking string literals do not.
