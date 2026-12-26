import { test } from "@playwright/test";
test("plum", async ({ page }) => {
  await page.goto("https://orchard.example/fruit");
});
