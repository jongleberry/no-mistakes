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
  await page.getByRole("button", { name: "Filter" }).click();
});
```

The lint analyzes inline callbacks containing direct call statements from a
named `test` import in a selected module. It skips callbacks with declarations,
helper calls, branches, or computed keys.

## Options

`registrationPackages` selects exact import specifiers for the named `test`
export. It defaults to `["@playwright/test"]`. For example, use
`["./fixture", "@suite/fixture", "@playwright/test"]` to include both
shared modules and the SDK. The rule follows renamed imports and local
`test.extend()` bindings without opening the imported module.

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. The lint recognizes `expect.soft`.
Polling a URL string does not satisfy a web-first assertion.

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

An awaited `expect(async () => { … }).toPass()` runs its callback until the assertions
inside pass, so those assertions confirm the destination. There, comparing a value that a
call returns, `expect(await page.getByRole("row").count()).toBe(3)` or
`expect(page.url()).toBe(url)`, confirms it too. An `expect(locator)` without `await` does not.

A `toPass` callback passed by name, or one with a declaration, a branch, a `return` or a
helper call, is not judged, and neither is the rest of that test.

## Related rules

Use [`playwright-test-flow`](../../rules/playwright-test-flow.md) for shared fixture
registrars and imported page objects.
