import { expect } from "@playwright/test";
import { test } from "../support/registrars";

test("reload needs confirmation and interaction", async ({ page }) => {
  await page.reload();
});

test("confirms a reload and acts on its page", async ({ page }) => {
  await page.reload();
  await expect(page).toHaveTitle("Orders");
  await page.getByRole("button").click();
});

test("a parent assertion does not confirm a popup navigation", async ({ page }) => {
  const popup = await page.waitForEvent("popup");
  await popup.goto("/orders");
  await expect(page).toHaveTitle("Home");
});

test("confirms and acts on the popup itself", async ({ page }) => {
  const event = "popup";
  const popup = await page.waitForEvent(event);
  await popup.goto("/orders");
  await expect(popup).toHaveTitle("Orders");
  await popup.getByRole("button").click();
});

test("keeps an unawaited popup promise incomplete", async ({ page }) => {
  const popup = page.waitForEvent("popup");
  await (await popup).goto("/orders");
});

test("checks a popup event in a template literal", async ({ page }) => {
  const popup = await page.waitForEvent(`popup`);
  await popup.goto("/orders");
});

test("checks navigation with a fixture-free template substitution", async ({ page }) => {
  const orderId = 42;
  await page.goto(`/orders/${orderId}`);
  await expect(page).toHaveTitle("Order");
  await page.getByRole("button").click();
});
