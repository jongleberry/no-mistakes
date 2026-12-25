import { test } from "@playwright/test";

test("ballot page", async ({ page }) => {
  await page.goto("/ballot");
});
