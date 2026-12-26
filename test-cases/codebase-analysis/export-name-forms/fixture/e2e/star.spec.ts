import { test } from "@playwright/test";

test("star page", async ({ page }) => {
  await page.goto("/star");
});
