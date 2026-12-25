import { test } from "@playwright/test";

test("shared beta page", async ({ page }) => {
  await page.goto("/shared-beta");
});
