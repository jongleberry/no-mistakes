import { test } from "@playwright/test";

test("dock", async ({ page }) => {
  await page.goto("/");
});
