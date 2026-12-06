import { test } from "@playwright/test";

test("sets a checkbox", async ({ page }) => {
  await page.goto("/form");
  await page.getByRole("checkbox").setChecked(true);
});
