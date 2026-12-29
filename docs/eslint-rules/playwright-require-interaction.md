# playwright-require-interaction

## Why

A navigational test can load the right page and still miss a broken user
control. Exercise the control the test is meant to cover.

## Shared fixtures

`registrationPackages` selects exact import specifiers for `test`, including
relative paths and aliases. The default is `["@playwright/test"]`. Include
that package in a custom list to keep direct registrations. The lint follows
renamed imports and local `test.extend({})` bindings within the file. It
never opens the imported module.

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. The lint recognizes `expect.soft`.
Polling a URL string does not satisfy a web-first assertion.

## Disallowed

```ts
import { expect, test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
});
```

An action with `trial: true`, such as `hover({ trial: true })`, does not help: Playwright
then only checks that the action is possible.

## Allowed

```ts
import { expect, test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
  await page.getByRole("button", { name: "Filter" }).click();
});
```

An awaited `hover()`, `clear()` or `setChecked()` is a user action too, like a click or a
fill.

The lint analyzes inline callbacks containing direct call statements from a
named `test` import in a selected module. It skips callbacks with declarations,
helper calls, branches, or computed keys. A reachable direct `beforeEach` or
`beforeAll` registration in the enclosing suite or file exempts the test
regardless of the hook's contents. A hook skipped by a literal condition,
such as `false && test.beforeEach(setup)`, does not exempt the test.
The rule skips tests in suites registered only behind a literal false condition,
such as `if (false) { test.describe("orders", registerOrders); }`.

The callback of an awaited `expect(async () => { … }).toPass()` is read like the test body:
an action inside it counts. A callback passed by name, or one with a declaration, a branch, a
`return` or a helper call, is not judged, and neither is the rest of that test.

## Related rules

Use [`playwright-test-flow`](../rules/playwright-test-flow.md) for shared fixture
registrars and imported page objects.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-require-interaction.md)
