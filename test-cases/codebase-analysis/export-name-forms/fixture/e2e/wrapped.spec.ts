import { test } from "@playwright/test";

test("wrapped page", async ({ page }) => {
  await page.goto("/wrapped");
});
