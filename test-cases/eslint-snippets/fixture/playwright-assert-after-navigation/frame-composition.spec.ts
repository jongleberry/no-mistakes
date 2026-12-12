import { expect, test } from "@playwright/test";

test("same frame", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("#panel")
      .getByText("Ready")
      .and(page.frameLocator("#panel").getByRole("heading")),
  ).toBeVisible();
});

test("mixed frames", async ({ page }) => {
  await page.goto("/");
  await expect(
    page.getByText("Ready").or(page.frameLocator("#panel").getByRole("heading")),
  ).toBeVisible();
});

test("different frames", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("#left")
      .getByText("Ready")
      .and(page.frameLocator("#right").getByRole("heading")),
  ).toBeVisible();
});

test("same indexed frame click still needs an assertion", async ({ page }) => {
  await page.goto("/");
  await page
    .frameLocator("iframe")
    .nth(0)
    .getByText("Save")
    .and(page.frameLocator("iframe").nth(0).getByRole("button"))
    .click();
});

test("different indexed frames", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe")
      .nth(0)
      .getByText("Ready")
      .or(page.frameLocator("iframe").nth(1).getByRole("heading")),
  ).toBeVisible();
});
