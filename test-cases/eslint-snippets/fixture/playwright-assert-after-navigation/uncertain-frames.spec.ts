import { expect, test } from "@playwright/test";

test("only the current destination is uncertain", async ({ page }) => {
  await page.goto("/first");
  await page.goto("/second");
  await expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .and(page.frameLocator(selector).getByRole("heading")),
  ).toBeVisible();
  await page.goto("/third");
});

test("different selectors with unknown indexes", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("#left")
      .nth(index)
      .getByText("Ready")
      .or(page.frameLocator("#right").nth(index).getByRole("heading")),
  ).toBeVisible();
});

test("unawaited assertion", async ({ page }) => {
  await page.goto("/");
  expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .or(page.frameLocator(selector).getByRole("heading")),
  ).toBeVisible();
});

test("generic matcher", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .or(page.frameLocator(selector).getByRole("heading")),
  ).toBeTruthy();
});
