import { test } from "@playwright/test";

test("clear page", async ({ page }) => {
  await page.goto("/clear");
});
