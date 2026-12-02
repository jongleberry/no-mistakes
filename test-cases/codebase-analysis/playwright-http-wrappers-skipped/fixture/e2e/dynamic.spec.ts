import { test } from "@playwright/test";

test("dynamic user", async ({ page }) => {
  await page.goto("/dynamic");
});
