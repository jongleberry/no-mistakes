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
