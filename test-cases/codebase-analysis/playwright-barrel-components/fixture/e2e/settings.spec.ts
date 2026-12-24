import { test } from "@playwright/test";
test("settings", async ({ page }) => {
  await page.goto("/settings");
});
