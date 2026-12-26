import { test } from "@playwright/test";

test("bay", async ({ page }) => {
  await page.goto("/bay");
});
