import { test } from "@playwright/test";

test("shared alpha page", async ({ page }) => {
  await page.goto("/shared-alpha");
});
