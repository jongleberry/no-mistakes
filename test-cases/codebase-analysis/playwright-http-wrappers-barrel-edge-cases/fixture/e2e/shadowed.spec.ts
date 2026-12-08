import { test } from "@playwright/test";

test("shadowed page", async ({ page }) => {
  await page.goto("/shadowed");
});
