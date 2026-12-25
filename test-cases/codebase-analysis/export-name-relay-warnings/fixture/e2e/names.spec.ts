import { test } from "@playwright/test";

test("names page", async ({ page }) => {
  await page.goto("/names");
});
