import { test } from "@playwright/test";

test("shared", async ({ page }) => {
  await page.goto("/shared");
});
