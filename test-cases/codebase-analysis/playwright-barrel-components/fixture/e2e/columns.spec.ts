import { test } from "@playwright/test";
test("columns", async ({ page }) => {
  await page.goto("/columns");
});
