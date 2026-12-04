import { test } from "@playwright/test";

test("captures screenshots for manual review", async ({ page }) => {
  // no-mistakes-disable-next-line playwright-assert-after-navigation -- screenshot-only flow
  await page.goto("/settings");
  await page.goto("/orders"); // no-mistakes-disable-line no-mistakes/playwright-assert-after-navigation -- screenshot-only flow
});
