import { test } from "@playwright/test";

test("community page", async ({ page }) => {
  await page.goto("/community");
});
