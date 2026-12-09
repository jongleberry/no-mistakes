import { test } from "@playwright/test";

test("ns-load page", async ({ page }) => {
  await page.goto("/ns-load");
});
