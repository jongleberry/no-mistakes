# playwright-no-absence-only-assertions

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
