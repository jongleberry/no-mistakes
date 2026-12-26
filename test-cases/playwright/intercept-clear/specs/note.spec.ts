import { test } from "@playwright/test";

test("note", async ({ page }) => {
  await page.goto("/note/1");
});
