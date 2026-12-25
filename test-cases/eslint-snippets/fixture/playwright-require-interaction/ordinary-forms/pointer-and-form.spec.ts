import { expect, test } from "@playwright/test";

test("opens the account menu on hover", async ({ page }) => {
  await page.goto("/account");
  await page.getByRole("button", { name: "Account" }).hover();
  await expect(page.getByRole("menu")).toBeVisible();
});

test("clears the search", async ({ page }) => {
  await page.goto("/orders?q=late");
  await page.getByRole("searchbox").clear();
  await expect(page.getByRole("row")).toHaveCount(3);
});

test("turns on alerts", async ({ page }) => {
  await page.goto("/settings");
  await page.getByRole("checkbox", { name: "Alerts" }).setChecked(true);
  await expect(page.getByText("Saved")).toBeVisible();
});

test("only checks that the button can be hovered", async ({ page }) => { // report
  await page.goto("/account");
  await page.getByRole("button", { name: "Account" }).hover({ trial: true });
  await expect(page.getByRole("menu")).toBeHidden();
});

test("only checks that the box can be set", async ({ page }) => { // report
  await page.goto("/settings");
  await page.getByRole("checkbox", { name: "Alerts" }).setChecked(true, { trial: true });
  await expect(page.getByText("Saved")).toBeHidden();
});

test("does not wait for the hover", async ({ page }) => { // report
  await page.goto("/account");
  page.getByRole("button", { name: "Account" }).hover();
  await expect(page.getByRole("menu")).toBeVisible();
});

test("only opens the page", async ({ page }) => { // report
  await page.goto("/account");
  await expect(page.getByRole("button", { name: "Account" })).toBeVisible();
});
