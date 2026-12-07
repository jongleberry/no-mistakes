import { test } from "@playwright/test";

test("dynamic page", async ({ page }) => {
  await page.goto("/dynamic");
});
