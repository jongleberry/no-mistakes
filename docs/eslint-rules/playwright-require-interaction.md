# playwright-require-interaction

## Why

A navigational test can load the right page and still miss a broken user
control. Exercise the control the test is meant to cover.

## Disallowed

```ts
import { expect, test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
});
```

## Allowed

```ts
import { test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click();
});
```

The lint analyzes inline callbacks containing direct call statements from a
named `test` import in `@playwright/test`. It skips callbacks with declarations,
helper calls, branches, or computed keys. A reachable direct `beforeEach` or
`beforeAll` registration in the enclosing suite or file exempts the test
regardless of the hook's contents. A hook skipped by a literal condition,
such as `false && test.beforeEach(setup)`, does not exempt the test.
The rule skips tests in suites registered only behind a literal false condition,
such as `if (false) { test.describe("orders", registerOrders); }`.

## Related rules

Use [`playwright-test-flow`](../rules/playwright-test-flow.md) for shared fixture
registrars and imported page objects.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-require-interaction.md)
