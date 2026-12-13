# `no-mistakes/playwright-selector-priority`

## Options

This rule has no options.

## Fix

Use `getByRole`, `getByLabel`, or `getByText` when the UI has semantic text;
use a test ID only when a semantic locator is not appropriate.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/playwright-selector-priority -- verifies generated CSS selector contract
// no-mistakes-disable-next-line playwright-selector-priority -- verifies generated CSS selector contract
// no-mistakes-disable-line playwright-selector-priority -- verifies generated CSS selector contract
// no-mistakes-disable-file playwright-selector-priority -- verifies generated CSS selector contract
page.locator(".generated-widget");
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
