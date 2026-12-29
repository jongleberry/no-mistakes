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
import { expect, test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
  await page.getByRole("button", { name: "Filter" }).click();
});
```

The lint analyzes inline callbacks containing direct call statements from a
named `test` import in a selected module. It skips callbacks with declarations,
helper calls, branches, or computed keys. A reachable direct `beforeEach` or
`beforeAll` registration in the enclosing suite or file exempts the test
regardless of the hook's contents. A hook skipped by a literal condition,
such as `false && test.beforeEach(setup)`, does not exempt the test.
The rule skips tests in suites registered only behind a literal false condition,
such as `if (false) { test.describe("orders", registerOrders); }`.

## Options

`registrationPackages` selects exact import specifiers for the named `test`
export. It defaults to `["@playwright/test"]`. For example, use
`["./fixture", "@suite/fixture", "@playwright/test"]` to include both
shared modules and the SDK. The rule follows renamed imports and local
`test.extend()` bindings without opening the imported module.

`allowTags` lists tags that opt out of the check. It defaults to `["@smoke"]`.
Use a tag in the test or suite title or in its `{ tag: ... }` details. Suite
tags apply to tests registered through a locally named suite callback.
Use `allowTags: []` to require interaction regardless of tags.

Listed modules can supply both `test` and `expect` through renamed imports,
namespace members or static `require` bindings. Direct named assertions from
`@playwright/test` remain available. The lint recognizes `expect.soft`.
Polling a URL string does not satisfy a web-first assertion.

## Fix

Add an awaited user action such as `click`, `fill`, `clear`, `hover`, `setChecked` or
`press`. Opening the page, inspecting it, and an action with `trial: true` leave the
interaction requirement unsatisfied.

## Suppression

```ts
import { test } from "@playwright/test";

// no-mistakes-disable-next-line playwright-require-interaction -- load-only availability probe
test("opens the status page", async ({ page }) => {
  await page.goto("/status");
});
```

The lint also supports `no-mistakes-disable-line` and `no-mistakes-disable-file`.

The callback of an awaited `expect(async () => { … }).toPass()` is read like the test body:
an action inside it counts. A callback passed by name, or one with a declaration, a branch, a
`return` or a helper call, is not judged, and neither is the rest of that test.

## Related rules

Use [`playwright-test-flow`](../../rules/playwright-test-flow.md) for shared fixture
registrars and imported page objects.
