import { expect, test } from "@playwright/test";

test("retries an action until its result shows", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => {
    await page.getByRole("button", { name: "Refresh" }).click();
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});

test("presses a key in a retried block", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => {
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toBeHidden();
  }).toPass();
});

test("retries only an assertion", async ({ page }) => { // report
  await page.goto("/orders");
  await expect(async () => {
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});

test("retries the navigation and only looks", async ({ page }) => { // report
  await expect(async () => {
    await page.goto("/orders");
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});

test("declares a value in the retried block", async ({ page, request }) => {
  await page.goto("/orders");
  await expect(async () => {
    const response = await request.get("/api/orders");
    expect(response.status()).toBe(200);
  }).toPass();
});

test("retries the navigation and an action", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders");
    await page.getByRole("button", { name: "Refresh" }).click();
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});
