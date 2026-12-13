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

test("equivalent first indexes with a dynamic selector", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(selector)
      .first()
      .getByText("Ready")
      .or(page.frameLocator(selector).nth(0).getByRole("heading")),
  ).toBeVisible();
});

test("equivalent last indexes", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe")
      .last()
      .getByText("Ready")
      .or(page.frameLocator("iframe").nth(-1).getByRole("heading")),
  ).toBeVisible();
});

const firstFrame = "iframe >> nth=0";

test("one selector can express several frame steps", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(firstFrame)
      .getByText("Ready")
      .or(page.frameLocator(firstFrame).getByText("Open"))
      .and(page.locator("iframe").first().contentFrame().getByRole("heading")),
  ).toBeVisible();
});

test("an expanded path can precede a selector chain", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .locator("iframe")
      .first()
      .contentFrame()
      .getByRole("heading")
      .and(page.frameLocator("iframe >> nth=0").getByText("Ready")),
  ).toBeVisible();
});
