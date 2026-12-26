import { test } from "@playwright/test";

test("ferry", async ({ page }) => {
  await page.goto("/");
});
