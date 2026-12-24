import { test } from "@playwright/test";
test("legal", async ({ page }) => {
  await page.goto("/legal");
});
