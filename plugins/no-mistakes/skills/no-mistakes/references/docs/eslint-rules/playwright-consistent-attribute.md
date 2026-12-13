# `no-mistakes/playwright-consistent-attribute`

## Options

- `selectorAttributes` lists recognized test-id attributes; it defaults to
  `["data-testid", "data-pw"]`.
- `canonicalAttribute` is the only accepted attribute among that set; it
  defaults to `"data-pw"`.

## Fix

Rename recognized non-canonical attributes to the configured canonical name.

## Suppression

```tsx
// eslint-disable-next-line no-mistakes/playwright-consistent-attribute -- vendor component contract requires data-testid
// no-mistakes-disable-next-line playwright-consistent-attribute -- vendor component contract requires data-testid
// no-mistakes-disable-line playwright-consistent-attribute -- vendor component contract requires data-testid
// no-mistakes-disable-file playwright-consistent-attribute -- vendor component contract requires data-testid
const vendorButton = <button data-testid="vendor-save">Save</button>;
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
