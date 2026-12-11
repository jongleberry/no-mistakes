import { test } from "@playwright/test";

test("palette page", async ({ page }) => {
  await page.goto("/palette");
});
