import { test } from "@playwright/test";

test("stamps page", async ({ page }) => {
  await page.goto("/stamps");
});
