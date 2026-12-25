import { test } from "@playwright/test";

test("broken", async ({ page }) => {
  await page.goto("/broken");
});
