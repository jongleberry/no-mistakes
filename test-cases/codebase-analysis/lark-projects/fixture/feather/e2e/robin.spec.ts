import { test } from "@playwright/test";
test("robin", async ({ page }) => {
  await page.goto("https://example.org/robin");
});
