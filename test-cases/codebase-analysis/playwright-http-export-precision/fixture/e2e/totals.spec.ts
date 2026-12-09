import { test } from "@playwright/test";

test("totals page", async ({ page }) => {
  await page.goto("/totals");
});
