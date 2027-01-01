import { test, expect } from "@playwright/test";

test("receiver", async ({ page }) => {
  await page.sail("/private");
});
