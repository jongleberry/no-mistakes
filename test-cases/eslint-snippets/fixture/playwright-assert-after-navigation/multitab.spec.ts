import { expect, test } from "@playwright/test";
import { openOrders } from "./multitab";

test("reports navigation after the branch limit", async ({ page, context }) => {
  await openOrders(page, context);
});

test("accepts an assertion after the branch limit", async ({ page, context }) => {
  await openOrders(page, context);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});
