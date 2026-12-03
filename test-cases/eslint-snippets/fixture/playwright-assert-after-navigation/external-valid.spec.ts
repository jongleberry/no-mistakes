import { test } from "@playwright/test";
import { assertExternal, assertExternalOptions, expect as externalExpect, openExternal } from "./external";

test("does not inspect navigation in an imported helper", async ({ page }) => {
  await openExternal(page);
});

test("leaves an awaited imported assertion helper on the page unknown", async ({ page }) => {
  await page.goto("/orders");
  await assertExternal(page);
});

test("an imported unknown expect makes the page assertion unknown", async ({ page }) => {
  await page.goto("/orders");
  await externalExpect(page.getByRole("heading")).toBeVisible();
});


test("an awaited imported helper receives the page in an inline object", async ({ page }) => {
  await page.goto("/orders");
  await assertExternalOptions({ page });
});
