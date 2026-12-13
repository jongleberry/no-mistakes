import { test } from "@playwright/test";
test("shows orders on desktop", async ({ page }) => {
  await page.goto("/orders");
});
