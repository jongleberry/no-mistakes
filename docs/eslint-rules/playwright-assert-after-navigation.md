# playwright-assert-after-navigation

Require an awaited web-first assertion on the destination after an awaited
`page.goto()` and before the next navigation or end of the test.

```ts
import { expect, test } from "@playwright/test";

test("opens orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
});
```

The lint analyzes direct calls in an inline test callback registered with a
named `test` import from `@playwright/test`. It skips callbacks with helper
calls, branches, computed keys, or other dynamic forms. For shared fixture
registrars and imported page objects, enable the
[`playwright-test-flow` check](../rules/playwright-test-flow.md).

An assertion before navigation or a generic assertion such as
`expect(visible).toBe(true)` leaves the destination unchecked.

## Suppression

Use `// no-mistakes-disable-next-line playwright-assert-after-navigation -- <reason>`
above the navigation. The lint also supports `no-mistakes-disable-line` and
`no-mistakes-disable-file`.
