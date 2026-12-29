# playwright-assert-after-navigation

## Why

An awaited assertion or an awaited `page.waitForURL()` on the same page
confirms that the test reached the page it meant to exercise.
When an assertion combines locators with `and()` or `or()`, both must target
the same frame. A page locator combined with an iframe locator cannot
confirm the destination. Clicking or hovering over such a composition leaves
any missing destination assertions reportable.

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
  await page.getByRole("button", { name: "Filter" }).click();
});
```

The lint analyzes inline callbacks containing direct call statements from a
named `test` import in a selected module. It skips callbacks with declarations,
helper calls, branches, or computed keys.

An awaited `expect(async () => { … }).toPass()` runs its callback until the assertions
inside pass, so those assertions confirm the destination. There, comparing a value that a
call returns, `expect(await page.getByRole("row").count()).toBe(3)` or
`expect(page.url()).toBe(url)`, confirms it too. An `expect(locator)` without `await` does not.

A `toPass` callback passed by name, or one with a declaration, a branch, a `return` or a
helper call, is not judged, and neither is the rest of that test.

## Related rules

Use [`playwright-test-flow`](../rules/playwright-test-flow.md) for shared fixture
registrars and imported page objects.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-assert-after-navigation.md)
