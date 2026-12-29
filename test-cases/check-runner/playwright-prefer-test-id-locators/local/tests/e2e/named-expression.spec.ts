import { test } from "@playwright/test";
import { expressionTest, expressionTest as renamed, helper } from "./named-wrappers";

test.describe("direct expression", () => {
  expressionTest.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  expressionTest("direct expression test", async ({ page }) => {
    await page.goto("/");
    await helper("open", async () => {
      await page.getByText("Publish entry").click();
    });
  });

  expressionTest("direct expression setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});

test.describe("renamed expression", () => {
  renamed.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  renamed("renamed expression test", async ({ page }) => {
    await page.goto("/");
    await helper("open", async () => {
      await page.getByText("Publish entry").click();
    });
  });

  renamed("renamed expression setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});
