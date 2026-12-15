import { test } from "@playwright/test";
test("sibling", async ({ page }) => {
  await page.goto("/sibling");
});
