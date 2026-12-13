# `no-mistakes/playwright-unique`

## Options

- `selectorAttributes` lists test-id attributes; it defaults to
  `["data-testid", "data-pw"]`.

## Fix

Rename one literal ID to describe its distinct control. Dynamic values are not
treated as a proof of uniqueness.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-unique -- fixture intentionally demonstrates duplicate markup
const fixture = <><i data-pw="item" /><i data-pw="item" /></>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
