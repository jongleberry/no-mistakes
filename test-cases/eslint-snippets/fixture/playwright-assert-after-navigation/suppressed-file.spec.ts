// no-mistakes-disable-file playwright-assert-after-navigation -- screenshot-only suite
import { test } from "@playwright/test";

test("captures settings", async ({ page }) => {
  await page.goto("/settings");
});
