import { test } from "@playwright/test";

test.describe.configure({ mode: "serial" });
test("opens checkout", async ({ page }) => {
  await page.goto("/checkout");
});
