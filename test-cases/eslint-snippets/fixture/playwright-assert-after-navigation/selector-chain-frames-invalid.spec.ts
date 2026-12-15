import { expect, test } from "@playwright/test";

test("different frames via literal chains", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
});

test("literal chain conflicts with explicit nth", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe").nth(1).getByText("Open")),
  ).toBeVisible();
});

test("literal chain conflicts with first and contentFrame", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=1")
      .getByText("Ready")
      .and(page.locator("iframe").first().contentFrame().getByRole("heading")),
  ).toBeVisible();
});

test("quoted separator with conflicting index reports", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator('iframe[title="a >> b"] >> nth=0')
      .getByText("Ready")
      .or(page.frameLocator('iframe[title="a >> b"] >> nth=1').getByText("Open")),
  ).toBeVisible();
});

test("quoted separator with different attribute values reports", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator('iframe[title="a >> b"]')
      .getByText("Ready")
      .and(page.frameLocator('iframe[title="a >> c"]').getByRole("heading")),
  ).toBeVisible();
});

test("multi-step chain conflicts with explicit locator chain index", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("div >> iframe >> nth=0")
      .getByText("Ready")
      .or(page.locator("div").frameLocator("iframe").nth(1).getByText("Open")),
  ).toBeVisible();
});

test("nested frame with conflicting inner chain index reports", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("#outer")
      .frameLocator("iframe >> nth=0")
      .getByText("Ready")
      .and(page.frameLocator("#outer").frameLocator("iframe").nth(1).getByRole("heading")),
  ).toBeVisible();
});

test("definite frame-depth mismatch survives ambiguous inner chain union", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> visible=true >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open"))
      .and(page.getByRole("heading")),
  ).toBeVisible();
});

test("definite frame-depth mismatch survives ambiguous right operand composition", async ({
  page,
}) => {
  await page.goto("/");
  await expect(
    page
      .getByRole("heading")
      .or(
        page
          .frameLocator("iframe >> visible=true >> nth=0")
          .getByText("Ready")
          .and(page.frameLocator("iframe >> nth=1").getByText("Open")),
      ),
  ).toBeVisible();
});

test("inner frame-depth mismatch survives outer composition with chain", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=0")
      .getByText("Ready")
      .or(page.getByText("Open"))
      .and(page.frameLocator("iframe >> nth=0").getByRole("heading")),
  ).toBeVisible();
});

test("inner right operand chain constrains frame against conflicting outer chain", async ({
  page,
}) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator(selector)
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=0").getByText("Open"))
      .and(page.frameLocator("iframe >> nth=1").getByRole("heading")),
  ).toBeVisible();
});

test("unindexed frame conflicts with non-zero literal chain index", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
});

test("explicit css engine leading whitespace does not match bare css body", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("css= iframe")
      .getByText("Ready")
      .or(page.frameLocator("iframe").getByText("Open")),
  ).toBeVisible();
});

test("leading css comment does not match bare selector body", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("/* frame */ iframe >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe").nth(0).getByText("Open")),
  ).toBeVisible();
});

test("non-canonical nth spelling does not match first", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=+0")
      .getByText("Ready")
      .or(page.frameLocator("iframe").first().getByText("Open")),
  ).toBeVisible();
});

test("unknown selector followed by first cannot match unindexed single frame", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe")
      .getByText("Ready")
      .or(page.frameLocator(selector).first().getByText("Open")),
  ).toBeVisible();
});

test("unchained data-testid frame selectors with different values report", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("data-testid=frame-a")
      .getByText("Ready")
      .or(page.frameLocator("data-testid=frame-b").getByText("Open")),
  ).toBeVisible();
});

test("unchained xpath frame selectors with different values report", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("xpath=//iframe[@id='a']")
      .getByText("Ready")
      .and(page.frameLocator("xpath=//iframe[@id='b']").getByRole("heading")),
  ).toBeVisible();
});

test("different unchained non-css frame selectors still report", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("data-testid =frame-a")
      .getByText("Ready")
      .or(page.frameLocator("data-testid=frame-b").getByText("Open")),
  ).toBeVisible();
});
