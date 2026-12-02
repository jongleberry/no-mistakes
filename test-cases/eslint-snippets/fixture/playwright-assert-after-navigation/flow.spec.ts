import * as pw from "@playwright/test";

pw.test("checks both paths", async (fixtures) => {
  const page = fixtures.page;
  await page.goto("/settings");
  if (process.env.MOBILE) {
    await pw.expect(page.getByRole("heading")).toBeVisible();
  } else {
    await pw.test.step("check desktop settings", async () => {
      await pw.expect(page.getByRole("heading")).toHaveText("Settings");
    });
  }
});

pw.test("misses the assertion on the early return", async ({ page }) => {
  await page.goto("/settings");
  if (process.env.MOBILE) return;
  await pw.expect(page.getByRole("heading")).toBeVisible();
});

pw.test("checks a different tab", async ({ page, context }) => {
  const other = await context.newPage();
  const response = await page.goto("/settings");
  pw.expect(response?.ok()).toBe(true);
  await pw.expect(other.getByRole("heading")).toBeVisible();
});

pw.test("starts an assertion without waiting for it", async ({ page }) => {
  await page.goto("/settings");
  pw.expect(page.getByRole("heading")).toBeVisible();
});

pw.test("returns the assertion promise", async ({ page }) => {
  await page.goto("/settings");
  const expect = pw.expect.configure({ timeout: 2000 });
  return expect(page.getByRole("heading")).toHaveText("Settings");
});

pw.test("calls an unrelated goto", async () => {
  const page = { goto: async () => {} };
  await page.goto();
});

pw.test.beforeEach(async ({ page }) => {
  await page.goto("/setup");
});

pw.test("checks a page opened in a fresh context", async ({ browser }) => {
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto("/settings");
  await pw.expect(page).toHaveTitle("Settings");
  await context.close();
});

pw.test("checks a screenshot after keyboard navigation", async ({ page }) => {
  await page.keyboard.press("Enter");
  await page.waitForURL("/settings");
  await pw.expect(page).toHaveScreenshot("settings.png");
});

pw.test("checks the URL after a direct navigation", async ({ page }) => {
  await page.goto("/settings");
  await pw.expect(page).not.toHaveURL("/login");
});

pw.test("checks a destination through an immediately invoked helper", async ({ page }) => {
  await page.goto("/settings");
  await (async (tab) => {
    await pw.expect(tab.getByRole("heading")).toHaveText("Settings");
  })(page);
});

pw.test("checks the path that can pass", async ({ page, browser }) => {
  await page.goto("/settings");
  if (browser.browserType().name() === "webkit") {
    throw new Error("Settings are unavailable in this browser");
  }
  await pw.expect(page).toHaveTitle("Settings");
});

pw.test("logs links without making an assertion", async ({ page }) => {
  await page.goto("/settings");
  for (const link of await page.getByRole("link").all()) {
    console.log(await link.textContent());
  }
});
