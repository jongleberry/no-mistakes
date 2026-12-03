import { expect, test } from "@playwright/test";

test("reports Orders before Settings when click is awaited in a wrapper", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/orders"),
    Promise.resolve(await page.getByRole("link", { name: "Orders" }).click()),
    await page.goto("/settings"),
    await expect(page).toHaveTitle("Settings"),
  ]);
});

test("accepts an Orders assertion after a click awaited in a wrapper", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/orders"),
    Promise.resolve(await page.getByRole("link", { name: "Orders" }).click()),
    await expect(page).toHaveTitle("Orders"),
  ]);
});

test("accepts a helper that asserts Home before clicking", async ({ page }) => {
  async function navigate() {
    await expect(page).toHaveTitle("Home");
    await page.getByRole("link", { name: "Orders" }).click();
  }
  await page.goto("/home");
  await Promise.all([page.waitForURL("/orders"), navigate()]);
  await expect(page).toHaveTitle("Orders");
});

test("reports Home when a helper can skip its assertion", async ({ page }) => {
  async function navigate() {
    if (process.env.CHECK_HOME) await expect(page).toHaveTitle("Home");
    await page.getByRole("link", { name: "Orders" }).click();
  }
  await page.goto("/home");
  await Promise.all([page.waitForURL("/orders"), navigate()]);
  await expect(page).toHaveTitle("Orders");
});
