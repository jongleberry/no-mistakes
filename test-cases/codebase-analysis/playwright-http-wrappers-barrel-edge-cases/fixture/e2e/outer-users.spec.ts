import { test } from "@playwright/test";

test("outer users page", async ({ page }) => {
  await page.goto("/outer-users");
});
