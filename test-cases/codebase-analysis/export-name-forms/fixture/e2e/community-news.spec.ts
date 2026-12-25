import { test } from "@playwright/test";

test("community news page", async ({ page }) => {
  await page.goto("/community-news");
});
