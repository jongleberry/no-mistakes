import { expect, test, type Page } from "@playwright/test";

async function clickOrders(page: Page) {
  await page.getByRole("link", { name: "Orders" }).click();
}

test("requires the first destination assertion when an awaited helper clicks", async ({ page }) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await clickOrders(page),
    page.waitForURL("/settings"),
    await page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Settings");
});

test("accepts an assertion between an awaited helper click and the next click", async ({
  page,
}) => {
  await Promise.all([
    page.waitForURL("/orders"),
    await clickOrders(page),
    await expect(page.getByRole("heading")).toHaveText("Orders"),
    page.waitForURL("/settings"),
    await page.getByRole("link", { name: "Settings" }).click(),
  ]);
  await expect(page.getByRole("heading")).toHaveText("Settings");
});
