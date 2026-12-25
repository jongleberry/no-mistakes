import { test } from "@playwright/test";
test("gauge", async ({ page }) => {
  await page.goto("/gauge");
});
