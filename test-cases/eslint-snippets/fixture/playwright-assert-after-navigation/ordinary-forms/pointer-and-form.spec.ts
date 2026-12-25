import { expect, test } from "@playwright/test";

const slow = { timeout: 5_000 };

test("clears the search without a check", async ({ page }) => {
  await page.goto("/orders?q=late"); // report
  await page.getByRole("searchbox").clear();
});

test("clears the search and checks the rows", async ({ page }) => {
  await page.goto("/orders?q=late");
  await page.getByRole("searchbox").clear();
  await expect(page.getByRole("row")).toHaveCount(3);
});

test("hovers without a check", async ({ page }) => {
  await page.goto("/account"); // report
  await page.getByRole("button", { name: "Account" }).hover();
});

test("does not wait for the hover", async ({ page }) => {
  await page.goto("/account"); // report
  page.getByRole("button", { name: "Account" }).hover();
});

test("hovers with shared options", async ({ page }) => {
  await page.goto("/account"); // report
  await page.getByRole("button", { name: "Account" }).hover({ ...slow });
});

test("clicks with shared options", async ({ page }) => {
  await page.goto("/account"); // report
  await page.getByRole("button", { name: "Account" }).click({ ...slow });
});

test("clicks with shared options and checks the menu", async ({ page }) => {
  await page.goto("/account");
  await page.getByRole("button", { name: "Account" }).click({ ...slow });
  await expect(page.getByRole("menu")).toBeVisible();
});
