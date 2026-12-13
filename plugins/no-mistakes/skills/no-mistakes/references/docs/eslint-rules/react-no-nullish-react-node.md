# `no-mistakes/react-no-nullish-react-node`

## Options

`unanalyzable` is `"finding"` or `"ignore"`. It defaults to `"finding"`. A
ReactNode type whose import cannot be resolved reports `unanalyzable` instead
of passing silently. `"ignore"` drops only that uncertain report.

## Fix

Check `undefined` explicitly when only an omitted prop should receive a
fallback; preserve an explicit `null` when it is meaningful.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/react-no-nullish-react-node -- API contract equates null and omission here
return <section>{children ?? <EmptyState />}</section>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names
`react-no-nullish-react-node` or `no-mistakes/react-no-nullish-react-node`.
Directive-looking string literals do not.
