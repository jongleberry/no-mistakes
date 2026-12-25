import { test } from "@playwright/test";

test("push calls page", async ({ page }) => {
  await page.goto("/push-calls");
});
