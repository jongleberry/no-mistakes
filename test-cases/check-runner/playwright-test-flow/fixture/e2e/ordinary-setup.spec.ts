import { setImmediate } from "node:timers";
import { URL } from "node:url";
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

test("builds a locator inline within a row filter", async ({ page }) => {
  await page.goto("/orders");
  await expect(page).toHaveURL("/orders");
  await page.getByRole("row").filter({ has: page.getByText("Order 12") }).click();
});
