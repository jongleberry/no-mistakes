import { expect, test } from "@playwright/test";

test("matching literal chains", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe>>nth=0").getByText("Open")),
  ).toBeVisible();
});

test("matching literal chain paired with nth and first", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=0")
      .getByText("Ready")
      .and(page.frameLocator("iframe").nth(+0).getByRole("heading"))
      .or(page.frameLocator("css=iframe >> nth=0").getByText("Done")),
  ).toBeVisible();
});

test("matching negative index literal chain paired with last", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe >> nth=-1")
      .getByText("Ready")
      .or(page.frameLocator("iframe").last().getByRole("heading")),
  ).toBeVisible();
});

test("quoted separator inside attribute selector is not split", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator('iframe[title="a >> b"] >> nth=0')
      .getByText("Ready")
      .and(page.frameLocator('iframe[title="a >> b"]').nth(0).getByRole("heading")),
  ).toBeVisible();
});

test("single quoted separator without chain matches itself", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("iframe[title='a >> b']")
      .getByText("Ready")
      .or(page.frameLocator("iframe[title='a >> b']").getByText("Open")),
  ).toBeVisible();
});

test("nested parens separator and child combinator stay intact", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("div > iframe:has(span >> em) >> nth=1")
      .getByText("Ready")
      .and(page.frameLocator("div > iframe:has(span >> em)").nth(1).getByRole("heading")),
  ).toBeVisible();
});

test("multi-step literal chain matches explicit locator chain", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("div >> iframe >> nth=1")
      .getByText("Ready")
      .or(page.locator("div").frameLocator("iframe").nth(1).getByText("Open")),
  ).toBeVisible();
});

test("matching unchained non-css frame selectors stay quiet", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("data-testid=frame-a")
      .getByText("Ready")
      .or(page.frameLocator("data-testid=frame-a").getByText("Open")),
  ).toBeVisible();
});

test("ambiguous selector engines and malformed chains skip conservatively", async ({ page }) => {
  await page.goto("/a");
  await expect(
    page
      .frameLocator("iframe >> visible=true >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/b");
  await expect(
    page
      .frameLocator('"Main" >> iframe >> nth=0')
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/c");
  await expect(
    page
      .frameLocator("//div >> iframe >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/d");
  await expect(
    page
      .frameLocator("iframe >>> div >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/e");
  await expect(
    page
      .frameLocator("iframe[title=`a >> b`] >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/f");
  await expect(
    page
      .frameLocator('iframe[title="unterminated')
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/g");
  await expect(
    page
      .frameLocator("iframe[title='a')")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/h");
  await expect(
    page
      .frameLocator("iframe[title='unclosed'")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/i");
  await expect(
    page
      .frameLocator("iframe >> ")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/j");
  await expect(
    page
      .frameLocator("iframe = bad >> nth=0")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/k");
  await expect(
    page
      .frameLocator("iframe >> nth=abc")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/l");
  await expect(
    page
      .frameLocator("iframe >> nth=99999999999999999999")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/m");
  await expect(
    page
      .frameLocator("css=")
      .getByText("Ready")
      .or(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
  await page.goto("/n");
  await expect(
    page
      .locator("iframe >> nth=0")
      .or(page.locator("iframe >> nth=1"))
      .contentFrame()
      .getByText("Ready")
      .and(page.frameLocator("iframe >> nth=1").getByText("Open")),
  ).toBeVisible();
});

test("equivalent unchained non-css frame selector spellings stay quiet", async ({ page }) => {
  await page.goto("/");
  await expect(
    page
      .frameLocator("xpath=//iframe")
      .getByText("Ready")
      .or(page.frameLocator("//iframe").getByText("Open")),
  ).toBeVisible();
  await page.goto("/");
  await expect(
    page
      .frameLocator("xpath=../iframe")
      .getByText("Ready")
      .and(page.frameLocator("../iframe").getByRole("heading")),
  ).toBeVisible();
  await page.goto("/");
  await expect(
    page
      .frameLocator("data-testid=frame-a")
      .getByText("Ready")
      .or(page.frameLocator("data-testid =frame-a").getByText("Open")),
  ).toBeVisible();
  await page.goto("/");
  await expect(
    page
      .frameLocator("id =frame-b")
      .getByText("Ready")
      .and(page.frameLocator("id=frame-b").getByRole("heading")),
  ).toBeVisible();
});
