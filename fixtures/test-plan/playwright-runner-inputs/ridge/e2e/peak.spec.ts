import { test } from "@playwright/test";

test("peak", async ({ page }) => {
  await page.goto("http://localhost:3000/peak");
});
