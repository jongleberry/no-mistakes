import { expect, test } from "@playwright/test";
import { checkOrders, countOrders, expectedRows } from "./orders";

test("retries a block of assertions", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => {
    await page.getByRole("button", { name: "Refresh" }).click();
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});

test("retries one assertion", async ({ page }) => {
  await page.goto("/orders");
  await expect(() => expect(page.getByRole("row")).toHaveCount(3)).toPass({ timeout: 5000 });
});

test("retries an awaited assertion", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => await expect(page).toHaveURL("/orders")).toPass();
});

test("retries the navigation too", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders");
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});

test("retries a helper", async ({ page }) => {
  await page.goto("/orders");
  await expect(checkOrders).toPass();
});

test("retries a block that calls a helper", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => {
    await checkOrders(page);
  }).toPass();
});

test("retries only an action", async ({ page }) => {
  await page.goto("/orders"); // report
  await expect(async () => {
    await page.getByRole("button", { name: "Refresh" }).click();
  }).toPass();
});

test("retries a navigation without an assertion", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders"); // report
  }).toPass();
});

test("does not await the retried block", async ({ page }) => {
  await page.goto("/orders"); // report
  expect(async () => {
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
});

test("retries a comparison of a count", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders");
    expect(await page.getByRole("row").count()).toBe(3);
  }).toPass();
});

test("retries comparisons of other values", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders");
    expect(page.url()).toContain("/orders");
  }).toPass();
  await page.goto("/orders/1");
  await expect(async () => {
    expect((await page.getByRole("heading").textContent())?.trim()).not.toBe("");
  }).toPass();
  await page.goto("/orders/2");
  await expect(async () => expect(await page.title()).toBe("Order 2")).toPass();
});

test("compares a value without a retry", async ({ page }) => {
  await page.goto("/orders"); // report
  expect(await page.getByRole("row").count()).toBe(3);
});

test("compares a value after the retried block", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders"); // report
  }).toPass();
  expect(await page.getByRole("row").count()).toBe(3);
});

test("retries a comparison through a helper", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders");
    expect(await countOrders(page)).toBe(3);
  }).toPass();
});

test("retries comparisons that read nothing", async ({ page }) => {
  await expect(async () => {
    await page.goto("/orders"); // report
    expect(expectedRows).toBe(3);
    expect(page.getByRole("row")).toHaveCount(3);
    expect(page.getByRole("dialog")).not.toBeVisible();
    expect(page).toHaveURL("/orders");
  }).toPass();
});

test("declares a value in the retried block", async ({ page, request }) => {
  await page.goto("/orders");
  await expect(async () => {
    const response = await request.get("/api/orders");
    expect(response.status()).toBe(200);
  }).toPass();
});

test("navigates again after the retried block", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => {
    await expect(page.getByRole("row")).toHaveCount(3);
  }).toPass();
  await page.goto("/orders/1"); // report
});

test("branches in the retried block", async ({ page, isMobile }) => {
  await page.goto("/orders");
  await expect(async () => {
    if (isMobile) await page.getByRole("button", { name: "Menu" }).click();
  }).toPass();
});

test("returns from the retried block", async ({ page }) => {
  await page.goto("/orders");
  await expect(async () => {
    return page.getByRole("button", { name: "Refresh" }).click();
  }).toPass();
});
