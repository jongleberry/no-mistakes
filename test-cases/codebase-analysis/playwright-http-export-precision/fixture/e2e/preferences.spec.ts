import { test } from "@playwright/test";

test("preferences page", async ({ page }) => {
  await page.goto("/preferences");
});
