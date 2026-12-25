import { test } from "@playwright/test";

test("profile calls page", async ({ page }) => {
  await page.goto("/profile-calls");
});
