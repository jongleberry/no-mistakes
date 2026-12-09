import { test } from "@playwright/test";

test("relay page", async ({ page }) => {
  await page.goto("/relay");
});
