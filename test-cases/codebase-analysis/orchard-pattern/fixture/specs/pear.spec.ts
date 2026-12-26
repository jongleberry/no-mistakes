import { test } from "@playwright/test";
test("pear", async ({ page }) => {
  await page.goto(`https://orchard.example/docs/${process.env.PEAR}`);
});
