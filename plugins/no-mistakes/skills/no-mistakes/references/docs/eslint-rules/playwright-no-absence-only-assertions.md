# playwright-no-absence-only-assertions

## Why

A Playwright test whose only assertions check element absence (`toHaveCount(0)`,
`toBeHidden()`, `not.toBeVisible()`, `not.toBeAttached()`, or their
`{ visible: false }` / `{ attached: false }` forms) passes even when the page,
menu, or list never rendered the state where the element would otherwise appear.
`expect(page).toHaveURL(...)` and unrelated value or promise assertions (`toBe`,
`toEqual`, `toBeOK`, `.resolves` / `.rejects`) do not confirm that the
surrounding UI rendered. Absence assertions in enclosing same-file `beforeEach`
hooks are included when evaluating each enclosed test.

## Disallowed

```ts
import { expect, test } from "@playwright/test";

test("non-author does not see delete button", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page).toHaveURL("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
```

## Allowed

```ts
import { expect, test } from "@playwright/test";

test("non-author does not see delete button", async ({ page }) => {
  await page.goto("/posts/1");
  await page.getByRole("button", { name: "Actions" }).click();
  await expect(page.getByRole("menu")).toBeVisible();
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
```

```ts
import { expect, test } from "@playwright/test";

test("waits for spinner to hide before checking orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(page.getByTestId("loading-spinner")).toBeHidden();
  await expect(page.getByText("Order #104")).toBeVisible();
});
```

## Options

- `registrationPackages` (`string[]`, optional): additional module specifiers
  exporting Playwright `test`, `expect`, or `mergeTests` alongside
  `@playwright/test` (default `[]`).
- `positiveAssertionHelpers` (`string[]`, optional): helper function or method
  names that perform positive UI assertions when called from a test (default
  `[]`).

## Fix

Assert a positive UI state in the same test or an enclosing same-file
`beforeEach` hook—such as the menu being open, the list rendering its items, or
a sibling row being visible—alongside the absence assertion.

## Suppression

```ts
import { expect, test } from "@playwright/test";

// no-mistakes-disable-next-line playwright-no-absence-only-assertions -- positive state verified in shared helper
test("non-author does not see delete button", async ({ page }) => {
  await page.goto("/posts/1");
  await expect(page.getByRole("button", { name: "Delete" })).toHaveCount(0);
});
```

The lint also supports `no-mistakes-disable-line` and `no-mistakes-disable-file`.

## Related rules

- [`playwright-assert-after-navigation`](playwright-assert-after-navigation.md)
  requires an awaited web-first assertion or URL wait after navigation.
- [`playwright-test-flow`](../../rules/playwright-test-flow.md) checks cross-file
  Playwright test flows for shared fixture registrars and page objects.
