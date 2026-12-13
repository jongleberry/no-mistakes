# `playwright-no-voided-locator`

## Options

This rule has no options. Enable it explicitly with
`"no-mistakes/playwright-no-voided-locator": "error"`.

## Fix

Use the locator in a web-first assertion or a Playwright action. Remove the
expression if the test does not need it. The rule offers no autofix because
the intended assertion or action depends on the test.

## Suppression

```ts
import { test } from "@playwright/test";

test("save", ({ page }) => {
  // no-mistakes-disable-next-line playwright-no-voided-locator -- fixture demonstrates a discarded locator
  void page.getByTestId("save");
});
```

Use `no-mistakes-disable-line` on the same line, or place a
`no-mistakes-disable-file` directive before the first token to suppress the rule
for the file.
