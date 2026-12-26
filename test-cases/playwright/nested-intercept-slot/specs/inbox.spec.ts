import { test } from "@playwright/test";

test("inbox", async ({ page }) => {
  await page.goto("/feed/inbox");
});
