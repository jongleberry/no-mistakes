import { expect, test } from "@playwright/test";

test("requires an assertion before a conditional navigation in a promise group", async ({
  page,
}) => {
  const orders = Boolean(process.env.ORDERS);
  await page.goto("/home");
  await Promise.all([orders && (await page.getByRole("link", { name: "Orders" }).click())]);
  if (orders) await page.waitForURL("/orders");
  await expect(page.getByRole("heading")).toHaveText(orders ? "Orders" : "Home");
});
