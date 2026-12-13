# `no-mistakes/playwright-prefer-get-by-test-id`

## Options

- `selectorAttributes` lists attributes recognized in exact CSS selectors; it
  defaults to `["data-testid", "data-pw"]`.

## Fix

Replace an exact configured test-id CSS selector with `getByTestId(value)`.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/playwright-prefer-get-by-test-id -- browser-only selector syntax is under test
// no-mistakes-disable-next-line playwright-prefer-get-by-test-id -- browser-only selector syntax is under test
// no-mistakes-disable-line playwright-prefer-get-by-test-id -- browser-only selector syntax is under test
// no-mistakes-disable-file playwright-prefer-get-by-test-id -- browser-only selector syntax is under test
page.locator('[data-pw="save-button"]');
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
