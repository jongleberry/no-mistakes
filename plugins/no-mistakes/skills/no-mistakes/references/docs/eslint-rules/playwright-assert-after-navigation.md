# playwright-assert-after-navigation

## Options

This rule has no options.

## Fix

Add an awaited web-first assertion after navigation and before the next
navigation or the end of the test. An earlier assertion or a generic
`expect(visible).toBe(true)` leaves the destination unchecked.

## Suppression

```ts
import { test } from "@playwright/test";

test("records the initial page for manual inspection", async ({ page }) => {
  // no-mistakes-disable-next-line playwright-assert-after-navigation -- manual inspection
  await page.goto("/orders");
});
```

The lint also supports `no-mistakes-disable-line` and `no-mistakes-disable-file`.
