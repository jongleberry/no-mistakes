import { test } from "@playwright/test";
test("opens inherited orders", async ({ page }) => {
  await page.goto("https://ignored.invalid/orders");
});
