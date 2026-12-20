import { test } from "@playwright/test";

test("opens the example", async ({ page }) => {
  await page.goto("/");
});
