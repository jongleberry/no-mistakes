import { expect, test } from "@playwright/test";

test("template frame", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(`#panel`)
      .getByText("Ready")
      .and(page.frameLocator("#panel").getByRole("heading")),
  ).toBeVisible();
});

test("content frame", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .locator("#panel")
      .contentFrame()
      .getByText("Ready")
      .or(page.locator("#panel").contentFrame().getByRole("heading")),
  ).toBeVisible();
});

test("unknown selector", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .or(page.frameLocator(selector).getByRole("heading")),
  ).toBeVisible();
});
