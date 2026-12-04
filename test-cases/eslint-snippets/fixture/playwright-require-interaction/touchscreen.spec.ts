import { test } from "@playwright/test";

test("taps through the touchscreen", async ({ page }) => {
  await page.goto("/");
  await page.touchscreen.tap(1, 1);
});
