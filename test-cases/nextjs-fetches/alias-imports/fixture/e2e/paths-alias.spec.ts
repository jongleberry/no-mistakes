import { test } from "@playwright/test";

test("paths-alias", async ({ page }) => {
  await page.goto("/paths-alias");
});
