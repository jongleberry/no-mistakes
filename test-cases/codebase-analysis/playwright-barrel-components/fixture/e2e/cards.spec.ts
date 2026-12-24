import { test } from "@playwright/test";
test("cards", async ({ page }) => {
  await page.goto("/cards");
});
