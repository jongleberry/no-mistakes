import { test } from "@playwright/test";
import { arrowTest, arrowTest as renamed, helper } from "./named-wrappers";

test.describe("direct arrow", () => {
  arrowTest.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  arrowTest("direct arrow test", async ({ page }) => {
    await page.goto("/");
    await helper("open", async () => {
      await page.getByText("Publish entry").click();
    });
  });

  arrowTest("direct arrow setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});

test.describe("renamed arrow", () => {
  renamed.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByText("Publish entry").click();
  });

  renamed("renamed arrow test", async ({ page }) => {
    await page.goto("/");
    await helper("open", async () => {
      await page.getByText("Publish entry").click();
    });
  });

  renamed("renamed arrow setup", async ({ page }) => {
    await page.getByText("Publish entry").click();
  });
});
