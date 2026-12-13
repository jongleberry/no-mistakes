# playwright-assert-after-navigation

## Why

An awaited assertion or an awaited `page.waitForURL()` on the same page
confirms that the test reached the page it meant to exercise.
When an assertion combines locators with `and()` or `or()`, both must target
the same frame. A page locator combined with an iframe locator cannot
confirm the destination. Clicking or hovering over such a composition leaves
any missing destination assertions reportable.

## Disallowed

```ts
import { test } from "@playwright/test";

test("opens orders", async ({ page }) => {
  await page.goto("/orders");
});
```

## Allowed

```ts
import { expect, test } from "@playwright/test";

test("opens orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
});
```

The lint analyzes inline callbacks containing direct call statements from a
named `test` import in `@playwright/test`. It skips callbacks with declarations,
helper calls, branches, or computed keys.

## Related rules

Use [`playwright-test-flow`](../rules/playwright-test-flow.md) for shared fixture
registrars and imported page objects.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-assert-after-navigation.md)
