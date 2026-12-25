import { test } from "@playwright/test";

test("computed page", async ({ page }) => {
  await page.goto("/computed");
});
