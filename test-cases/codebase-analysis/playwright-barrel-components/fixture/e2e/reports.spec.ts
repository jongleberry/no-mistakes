import { test } from "@playwright/test";
test("reports", async ({ page }) => {
  await page.goto("/reports");
});
