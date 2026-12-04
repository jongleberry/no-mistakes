import { expect, test } from "@playwright/test";

test("finishes an explicit await inside a nested group before the next outer member", async ({
  page,
}) => {
  await Promise.all([
    Promise.all([await page.goto("/orders")]),
    await expect(page).toHaveTitle("Orders"),
  ]);
});

test("keeps a pending navigation inside a nested group when the outer assertion runs first", async ({
  page,
}) => {
  await Promise.all([
    await expect(page).toHaveTitle("Start"),
    Promise.all([await page.goto("/orders")]),
  ]);
});

test("settles only the first URL check in a helper with one sibling click", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    (async () => {
      await page.waitForURL("/orders");
      await expect(page).toHaveTitle("Orders");
      await page.waitForURL("/orders");
    })(),
  ]);
});

test("settles the second URL check when a second sibling click is available", async ({ page }) => {
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    (async () => {
      await page.waitForURL("/orders");
      await expect(page).toHaveTitle("Orders");
      await page.waitForURL("/orders");
    })(),
    page.getByRole("link", { name: "Orders" }).click(),
  ]);
});

test("keeps an earlier assertion that completes before the click confirming a wait", async ({
  page,
}) => {
  await page.goto("/start");
  await Promise.all([
    page.waitForURL("/orders"),
    await expect(page).toHaveTitle("Start"),
    await page.getByRole("link", { name: "Orders" }).click(),
  ]);
  await expect(page).toHaveTitle("Orders");
});

test("still reports the earlier navigation if its title is asserted after the next click", async ({
  page,
}) => {
  await page.goto("/start");
  await Promise.all([
    page.waitForURL("/orders"),
    await page.getByRole("link", { name: "Orders" }).click(),
    await expect(page).toHaveTitle("Orders"),
  ]);
  await expect(page).toHaveTitle("Orders");
});

test("settles one execution of a repeated helper URL-check site", async ({ page }) => {
  async function waitForOrders() {
    await page.waitForURL("/orders");
  }
  await Promise.all([
    page.getByRole("link", { name: "Orders" }).click(),
    (async () => {
      await waitForOrders();
      await expect(page).toHaveTitle("Orders");
      await waitForOrders();
    })(),
  ]);
});

test("uses the obligations at the actual click after an assertion in the awaited helper", async ({
  page,
}) => {
  await page.goto("/start");
  await Promise.all([
    page.waitForURL("/orders"),
    await (async () => {
      await expect(page).toHaveTitle("Start");
      await page.getByRole("link", { name: "Orders" }).click();
    })(),
  ]);
  await expect(page).toHaveTitle("Orders");
});
