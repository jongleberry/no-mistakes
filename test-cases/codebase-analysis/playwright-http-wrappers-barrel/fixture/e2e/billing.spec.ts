import { test } from "@playwright/test";

test("billing page", async ({ page }) => {
  await page.goto("/billing");
});
