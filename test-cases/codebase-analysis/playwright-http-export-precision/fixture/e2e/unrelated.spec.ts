import { test } from "@playwright/test";

test("unrelated page", async ({ page }) => {
  await page.goto("/unrelated");
});
