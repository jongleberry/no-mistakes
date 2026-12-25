import { test } from "@playwright/test";

test("boot page", async ({ page }) => {
  await page.goto("/boot");
});
