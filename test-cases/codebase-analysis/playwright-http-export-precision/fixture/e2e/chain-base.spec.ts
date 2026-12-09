import { test } from "@playwright/test";

test("chain-base page", async ({ page }) => {
  await page.goto("/chain-base");
});
