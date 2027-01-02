import { test } from "@playwright/test";
test("weather", async ({ page }) => {
  await page.goto("/weather");
  await page.getByRole("link").click();
});
