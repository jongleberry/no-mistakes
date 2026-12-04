import { expect, test } from "@playwright/test";

test("does not count a trial click", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: "Save" }).click({ trial: true });
  await expect(page).toHaveTitle("Home");
});

test("does not count a trial click from a const", async ({ page }) => {
  const trial = true;
  await page.goto("/reports");
  await page.getByRole("button", { name: "Save" }).click({ trial });
  await expect(page).toHaveTitle("Reports");
});

test("does not count a later trial spread", async ({ page }) => {
  await page.goto("/reports");
  await page.getByRole("button", { name: "Save" }).click({ trial: false, ...{ trial: true } });
  await expect(page).toHaveTitle("Reports");
});

test("does not count a repeated trial spread", async ({ page }) => {
  const trialOptions = { trial: true };
  await page.goto("/reports");
  await page.getByRole("button", { name: "Save" }).click({ ...trialOptions, ...trialOptions });
  await expect(page).toHaveTitle("Reports");
});

test("does not count a computed trial key", async ({ page }) => {
  await page.goto("/reports");
  await page.getByRole("button", { name: "Save" }).click({ ["trial"]: true });
  await expect(page).toHaveTitle("Reports");
});
