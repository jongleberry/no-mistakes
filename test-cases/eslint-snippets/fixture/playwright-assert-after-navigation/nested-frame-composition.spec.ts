import { expect, test } from "@playwright/test";

test("inner union on the left", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .or(page.frameLocator(otherSelector).getByText("Open"))
      .and(page.getByRole("heading")),
  ).toBeVisible();
});

test("inner intersection on the right", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .getByRole("heading")
      .or(
        page
          .frameLocator(selector)
          .getByText("Ready")
          .and(page.frameLocator(otherSelector).getByText("Open")),
      ),
  ).toBeVisible();
});

test("the inner right operand constrains the frame", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .or(page.frameLocator("#left").getByText("Open"))
      .and(page.frameLocator("#right").getByRole("heading")),
  ).toBeVisible();
});
