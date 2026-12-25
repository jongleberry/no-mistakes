import { test } from "@playwright/test";

test("menu", async ({ page }) => {
  await page.goto("/menu");
  await page.getByText("Save").click();
});
