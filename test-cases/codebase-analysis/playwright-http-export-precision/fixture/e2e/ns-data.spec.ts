import { test } from "@playwright/test";

test("ns-data page", async ({ page }) => {
  await page.goto("/ns-data");
});
