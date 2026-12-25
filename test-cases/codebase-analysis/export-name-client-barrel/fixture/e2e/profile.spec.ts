import { test } from "@playwright/test";

test("profile page", async ({ page }) => {
  await page.goto("/profile");
});
