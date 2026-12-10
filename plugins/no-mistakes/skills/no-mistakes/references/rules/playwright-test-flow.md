Check shared fixture registrars and imported page objects with the configured Playwright project.

## Full reference (copied from docs/rules/playwright-test-flow.md)

# playwright-test-flow

Check cross-file Playwright test flows. A navigation needs an awaited web-first
assertion on the same page before the next navigation on that page or the end
of the test. A test that navigates also needs a user action, such as a click or
fill. Mark deliberate navigation-only tests with the `@smoke` tag.

Enable the rule for a [configured Playwright project](../docs/configuration/tests.md#playwright):

```yaml
rules:
  - rule: playwright-test-flow
    tests:
      playwright: [browser]
```

The check follows named imports and re-exports of a shared registrar derived
from `@playwright/test`, such as a fixture module exporting `base.extend({})`.
For imported page-object classes, it follows pages passed to the constructor,
statically initialized locator fields, and awaited zero-argument methods whose
bodies use or return those fields. The check follows returned navigation
promises and locators. Assertions on another page and generic boolean
assertions leave the navigation unchecked.

```ts
// fixtures.ts
import { test as base } from "@playwright/test";
export const test = base.extend({});
```

```ts
// orders.spec.ts
import { test } from "./fixtures";

test("opens orders", async ({ page }) => {
  await page.goto("/orders"); // Missing destination assertion and interaction
});
```

Add a locator assertion and perform a user action in the callback:

```ts
import { expect } from "@playwright/test";
import { test } from "./fixtures";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading", { name: "Orders" })).toBeVisible();
  await page.getByRole("button", { name: "Filter" }).click();
});
```

Use direct, ordered statements with static property names and stable bindings.
When a callback or helper depends on dynamic control flow, rewrite it into a
static form for analysis. Use the
navigation assertion lint
and interaction lint for
plain tests with direct imports from `@playwright/test`.

## Suppression

Add `// no-mistakes-disable-next-line playwright-test-flow -- <reason>` above
the reported test registration or navigation. For a navigation in a page
object, place the comment above the call in the test. The rule also supports
`no-mistakes-disable-line` and `no-mistakes-disable-file`.
