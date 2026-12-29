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

## Related rules

- [`playwright-assert-after-navigation`](playwright-assert-after-navigation.md)
  requires an awaited web-first assertion or URL wait after navigation.
- [`playwright-test-flow`](../rules/playwright-test-flow.md) checks cross-file
  Playwright test flows for shared fixture registrars and page objects.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/playwright-no-absence-only-assertions.md)
