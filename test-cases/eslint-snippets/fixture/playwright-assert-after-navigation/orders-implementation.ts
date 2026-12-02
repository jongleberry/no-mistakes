import { expect, test, type Page } from "@playwright/test";

export async function goToOrders(tab: Page) {
  await tab.goto("/orders");
}

export async function checkOrders(tab: Page) {
  await test.step("check the orders page", async () => {
    await expect(tab.getByRole("heading")).toHaveText("Orders");
  });
}

export const goSomewhere = process.env.SUPPORT
  ? async (tab: Page) => tab.goto("/support")
  : async (tab: Page) => tab.goto("/help");
