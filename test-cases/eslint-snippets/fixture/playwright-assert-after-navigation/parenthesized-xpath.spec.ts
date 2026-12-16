import { expect, test } from "@playwright/test";

test("equivalent frame selectors", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("(//iframe)[1]")
      .getByText("Ready")
      .or(page.frameLocator("xpath=(//iframe)[1]").getByText("Open")),
  ).toBeVisible();
});

test("different frame indices", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("(//iframe)[1]")
      .getByText("Ready")
      .or(page.frameLocator("xpath=(//iframe)[2]").getByText("Open")),
  ).toBeVisible();
});
