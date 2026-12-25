import { test } from "@playwright/test";

test("opens a page", async ({ page }) => {
  await page.goto(`/${process.env.TARGET_PAGE}`);
});
