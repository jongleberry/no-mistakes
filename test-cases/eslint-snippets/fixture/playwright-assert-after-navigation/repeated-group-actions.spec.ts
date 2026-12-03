import { expect, test } from "@playwright/test";

test("requires a destination assertion after the second awaited click", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/one"),
    await page.getByRole("link", { name: "One" }).click(),
    await page.getByRole("link", { name: "Two" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/two");
});

test("settles both awaited clicks when the group has two URL checks", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/one"),
    page.waitForURL("/two"),
    await page.getByRole("link", { name: "One" }).click(),
    await page.getByRole("link", { name: "Two" }).click(),
  ]);
  await expect(page.getByRole("heading")).toBeVisible();
  await page.waitForURL("/two");
});

test("checks navigation promises contributed by nested literal spreads", async ({ page }) => {
  await Promise.all([...[[null], ...[page.goto("/orders")]]]);
});

test("preserves explicit await ordering within literal spreads", async ({ page }) => {
  await Promise.all([...[await page.goto("/orders")], await expect(page).toHaveTitle("Orders")]);
});

test("a concurrent assertion from a literal spread cannot satisfy a concurrent navigation", async ({
  page,
}) => {
  await Promise.all([...[[null], page.goto("/orders"), ...[expect(page).toHaveTitle("Orders")]]]);
});
