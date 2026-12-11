import { expect, test } from "@playwright/test";
test("alternate project", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading")).toBeVisible();
  await page.getByRole("button").click();
});
