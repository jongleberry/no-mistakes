import { test } from "@playwright/test";

test("cast page", async ({ page }) => {
  await page.goto("/cast");
});
