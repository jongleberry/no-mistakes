import { test } from "@playwright/test";
test("kite", async ({ page }) => {
  await page.goto("https://example.org/kite");
});
