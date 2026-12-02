import { expect, test } from "@playwright/test";
import { checkOrders, goToOrders } from "./orders";

test("navigates in a promise group", async ({ page }) => {
  await Promise.all([page.goto("/orders")]);
});

test("checks concurrently with navigation", async ({ page }) => {
  await Promise.all([
    page.goto("/orders"),
    expect(page.getByRole("heading")).toHaveText("Orders"),
  ]);
});

test("uses concurrent helpers that navigate and assert", async ({ page }) => {
  await Promise.all([goToOrders(page), checkOrders(page)]);
});

test("waits for a click-driven navigation", async ({ page }) => {
  await Promise.all([page.waitForURL("/orders"), page.getByRole("link").click()]);
});

test("asserts after the group finishes", async ({ page }) => {
  await Promise.all([page.getByRole("link").click(), page.waitForURL("/orders")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("checks an already settled navigation inside the group", async ({ page }) => {
  await page.goto("/orders");
  await Promise.all([expect(page.getByRole("heading")).toHaveText("Orders"), page.title()]);
});

test("checks two independently opened tabs", async ({ page, context }) => {
  const other = await context.newPage();
  await Promise.all([page.goto("/orders"), other.goto("/settings")]);
  await expect(page.getByRole("heading")).toHaveText("Orders");
  await expect(other.getByRole("heading")).toHaveText("Settings");
});
