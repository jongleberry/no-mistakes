import { test } from "@playwright/test";
test("opens an external link", async ({ page }) => {
  await page.goto("https://ignored.invalid/orders");
});
