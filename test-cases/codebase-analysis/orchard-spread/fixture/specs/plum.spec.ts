import { test } from "@playwright/test";
test("plum", async ({ page }) => {
  await page.goto("/garden/fruit");
});
