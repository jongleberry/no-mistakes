import { test } from "@playwright/test";

test("static user", async ({ page }) => {
  await page.goto("/static");
});
