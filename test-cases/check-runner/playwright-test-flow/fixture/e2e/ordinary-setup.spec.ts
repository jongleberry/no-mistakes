import { setImmediate } from "node:timers";
import { expect } from "@playwright/test";

import { test } from "../support/registrars";
import { runTask } from "../support/task";

setImmediate(() => {
  console.log("orders ready");
});
runTask("prepare orders", () => {
  console.log("prepared");
});

test("builds a URL before checking the destination", async ({ page }) => {
  const localState = { page, retries: Number("2") };
  const destination = new URL("/orders", "https://example.test");
  await page.goto(destination.href);
  await expect(page).toHaveURL(destination.href);
  await page.getByRole("button", { name: "Refresh" }).click();
});

test("interacts with a described filtered locator", async ({ page }) => {
  await page.goto("/orders");
  const row = page.getByRole("row").filter({ has: page.getByText("Order 12") }).describe("Order 12 row");
  await expect(row).toBeVisible();
  await row.click();
});

test("asserts and interacts inside an iframe", async ({ page }) => {
  await page.goto("/orders");
  const frame = page.frameLocator("iframe").frameLocator("iframe");
  const heading = page.locator("iframe").contentFrame().getByRole("heading");
  await expect(heading).toBeVisible();
  await frame.getByRole("button").click();
  await frame.owner().click();
});

test("uses an effective trial option from an inline spread", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click({ ...{ trial: true } });
});

test("uses a constant trial option", async ({ page }) => {
  const dryRun = true;
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click({ trial: dryRun });
});

test("a later spread can enable an action", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click({ trial: true, ...{ trial: false } });
});

test("a known action clears the need to resolve other trial options", async ({ page }) => {
  await page.goto("data:text/html,<button onclick=\"this.textContent='Refreshed'\">Refresh</button>");
  const button = page.getByRole("button");
  await expect(button).toHaveText("Refresh");
  await button.click({ trial: process.env.PLAYWRIGHT_TRIAL === "1" });
  await button.click();
  await expect(button).toHaveText("Refreshed");
});

test("counts a file upload with a spread-built payload", async ({ page }) => {
  const csvPayload = {
    name: "orders.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("id\n12"),
  };
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.locator("input[type=file]").setInputFiles({ ...csvPayload });
});

test("counts a page click with an explicit selector and options", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.click("button", { trial: false });
});

test("counts a drag with its target preceding the options", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("listitem").dragTo(page.getByRole("list"), { trial: false });
  await page.dragAndDrop("#order", "#destination", { trial: false });
});

test("a runtime-dependent trial option alone leaves interaction unproved", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("button").click({ trial: process.env.PLAYWRIGHT_TRIAL === "1" });
});
