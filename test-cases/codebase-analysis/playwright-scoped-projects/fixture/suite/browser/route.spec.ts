import { test } from "@playwright/test";
test("opens orders", async ({ page }) => {
  await page.goto("https://store.invalid/orders");
});
