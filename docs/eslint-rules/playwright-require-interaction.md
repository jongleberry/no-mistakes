# playwright-require-interaction

Require a user action in a Playwright test that navigates with `page.goto()`.

```ts
import { test } from "@playwright/test";

test("filters orders", async ({ page }) => {
  await page.goto("/orders");
  await page.getByRole("button", { name: "Filter" }).click();
});
```

Opening the page, inspecting it, and hovering leave the interaction requirement
unsatisfied. Add a user action such as `click`, `fill`, or `press`.

The lint analyzes direct calls in an inline test callback registered with a
named `test` import from `@playwright/test`. It skips callbacks with helper
calls, branches, computed keys, or other dynamic forms. For shared fixture
registrars and imported page objects, enable the
[`playwright-test-flow` check](../rules/playwright-test-flow.md).

## Options

`allowTags` lists tags that opt out of the check. It defaults to `["@smoke"]`.
Use a tag in the test title or in the test's `{ tag: ... }` details. Use
`allowTags: []` to require interaction regardless of tags.

## Suppression

Use `// no-mistakes-disable-next-line playwright-require-interaction -- <reason>`
above the test registration. The lint also supports `no-mistakes-disable-line`
and `no-mistakes-disable-file`.
