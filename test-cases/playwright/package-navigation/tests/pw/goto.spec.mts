import { test } from "@playwright/test";

test("a configured built-in keeps its project base", async ({ page }) => {
  const path = "../settings";
  await page.goto(path);
});
