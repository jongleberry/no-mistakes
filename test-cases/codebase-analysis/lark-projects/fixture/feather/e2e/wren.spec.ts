import { test } from "@playwright/test";
test("wren", async ({ page }) => {
  await page.goto("https://example.org/wren");
});
