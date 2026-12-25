import { test } from "@playwright/test";

test("other page", async ({ page }) => {
  await page.goto("/other");
});
