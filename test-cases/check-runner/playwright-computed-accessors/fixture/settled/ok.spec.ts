import { test } from "@playwright/test";
test("settled", async ({ page }) => {
  await page.goto("/settled");
});
