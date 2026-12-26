import { test } from "@playwright/test";

test("category page", async ({ page }) => {
  await page.goto("/category");
});
