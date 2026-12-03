import { expect as baseExpect, test } from "@playwright/test";

const configuredExpect = baseExpect.configure({ timeout: 5000 });
const localAliasExpect = baseExpect;
const { expect: destructuredExpect } = require("@playwright/test");
const customExpect = (_value: unknown) => ({ toBeVisible: async () => {} });

test("accepts configured and aliased same-file Playwright expect", async ({ page }) => {
  await page.goto("/settings");
  await configuredExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/orders");
  await localAliasExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/account");
  await destructuredExpect(page.getByRole("heading")).toBeVisible();
});

test("does not treat a local custom expect as a web-first assertion", async ({ page }) => {
  await page.goto("/orders");
  await customExpect(page.getByRole("heading")).toBeVisible();
});
