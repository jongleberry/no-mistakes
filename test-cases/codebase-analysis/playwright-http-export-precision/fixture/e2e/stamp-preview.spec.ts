import { test } from "@playwright/test";

test("stamp-preview page", async ({ page }) => {
  await page.goto("/stamp-preview");
});
