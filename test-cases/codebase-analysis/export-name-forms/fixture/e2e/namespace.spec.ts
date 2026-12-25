import { test } from "@playwright/test";

test("namespace page", async ({ page }) => {
  await page.goto("/namespace");
});
