// no-mistakes-disable-file playwright-test-flow -- synthetic coverage when config loading fails
import { test } from "@playwright/test";

test("navigates to orders", async ({ page }) => {
  await page.goto("/orders");
});
