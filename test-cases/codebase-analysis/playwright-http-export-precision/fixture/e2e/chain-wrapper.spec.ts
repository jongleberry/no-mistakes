import { test } from "@playwright/test";

test("chain-wrapper page", async ({ page }) => {
  await page.goto("/chain-wrapper");
});
