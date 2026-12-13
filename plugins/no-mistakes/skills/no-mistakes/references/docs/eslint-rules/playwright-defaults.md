# `no-mistakes/playwright-defaults`

## Options

- `selectorAttributes` lists attributes treated as test IDs. It defaults to
  `["data-testid", "data-pw"]`.

## Fix

Give the passed-through prop a literal default, or use a literal test-id value
at the JSX site.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-defaults -- selector is supplied by a generated host
// no-mistakes-disable-next-line playwright-defaults -- selector is supplied by a generated host
// no-mistakes-disable-line playwright-defaults -- selector is supplied by a generated host
// no-mistakes-disable-file playwright-defaults -- selector is supplied by a generated host
return <button data-pw={testId}>Save</button>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
