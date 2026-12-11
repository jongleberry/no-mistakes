import { test } from "@playwright/test";

test.describe("destructured setup", () => {
  test("uses the aliased hook", async ({ page }) => {
    await page.goto("/orders");
  });

  const { beforeEach: setup } = test;
  setup(async ({ page }) => {
    await page.getByRole("button").click();
  });
});

test.describe("block setup", () => {
  {
    test.beforeAll(async ({ browser }) => {
      const page = await browser.newPage();
      await page.getByRole("button").click();
      await page.close();
    });
  }

  test("uses the hook from the enclosing suite", async ({ page }) => {
    await page.goto("/orders");
  });
});
