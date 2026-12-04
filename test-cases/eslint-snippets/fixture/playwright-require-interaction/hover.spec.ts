import { test } from "@playwright/test";

test("hovers a control", async ({ page }) => {
  await page.goto("/menu");
  await page.getByRole("button").hover();
});
