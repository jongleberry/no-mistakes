# `no-mistakes/playwright-no-empty`

## Options

- `selectorAttributes` lists test-id attributes; it defaults to
  `["data-testid", "data-pw"]`.

## Fix

Use a descriptive non-empty literal or remove the test-id attribute when the
element should not be a selector target.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-no-empty -- fixture verifies legacy empty-attribute rendering
return <button data-pw="">Save</button>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
