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
