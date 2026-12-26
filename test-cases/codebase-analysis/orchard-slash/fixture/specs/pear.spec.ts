import { test } from "@playwright/test";
test("pear", async ({ page }) => {
  await page.goto("guide");
});
