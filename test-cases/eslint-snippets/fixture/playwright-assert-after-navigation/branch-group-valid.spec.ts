import { expect, test } from "@playwright/test";

test("accepts an assertion before either conditional path navigates", async ({ page }) => {
  const orders = Boolean(process.env.ORDERS);
  await page.goto("/home");
  await expect(page.getByRole("heading")).toHaveText("Home");
  await Promise.all([orders && (await page.getByRole("link", { name: "Orders" }).click())]);
  if (orders) await page.waitForURL("/orders");
  await expect(page.getByRole("heading")).toHaveText(orders ? "Orders" : "Home");
});

test("accepts the home assertion on the path that navigates", async ({ page }) => {
  const orders = Boolean(process.env.ORDERS);
  await page.goto("/home");
  await Promise.all([
    orders &&
      (await expect(page.getByRole("heading")).toHaveText("Home"),
      await page.getByRole("link", { name: "Orders" }).click()),
  ]);
  if (orders) await page.waitForURL("/orders");
  await expect(page.getByRole("heading")).toHaveText(orders ? "Orders" : "Home");
});
