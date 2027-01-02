import { test } from "@playwright/test";
test("forecast", async ({ page }) => {
  await page.goto("/forecast");
});
