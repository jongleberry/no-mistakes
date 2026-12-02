import { expect, type Page } from "@playwright/test";

export async function goToOrders(tab: Page) {
  await tab.goto("/orders");
}

export async function checkOrders(tab: Page) {
  await expect(tab.getByRole("heading")).toHaveText("Orders");
}

export const goSomewhere = process.env.SUPPORT
  ? async (tab: Page) => tab.goto("/support")
  : async (tab: Page) => tab.goto("/help");
