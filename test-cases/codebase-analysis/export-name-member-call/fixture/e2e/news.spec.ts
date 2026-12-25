import { test } from "@playwright/test";

test("news page", async ({ page }) => {
  await page.goto("/news");
});
