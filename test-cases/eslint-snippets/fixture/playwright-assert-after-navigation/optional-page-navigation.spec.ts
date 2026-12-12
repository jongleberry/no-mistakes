import { test } from "@playwright/test";

test("reports optional navigation on the built-in page fixture", async ({ page }) => {
  await page?.goto("/orders");
});
