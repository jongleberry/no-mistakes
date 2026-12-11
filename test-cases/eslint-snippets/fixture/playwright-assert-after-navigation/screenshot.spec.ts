import { test } from "@playwright/test";

test("captures the destination for debugging", async ({ page }) => {
  await page.goto("/orders");
  await page.screenshot();
});
