import { test, expect } from "@playwright/test";
test("details", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link").click();
  await expect(page).toHaveURL(/\/records\?id=/);
});
