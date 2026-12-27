import { test } from "@playwright/test";

test("visits the shop", async ({ page }) => {
  await page.goto("/");
});
