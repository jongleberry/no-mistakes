async function dependent() {
  const { key } = await first();
  await second(key);
  await third();
}
async function conditional(flag) {
  await first();
  await second(flag ? "a" : "b");
  await third();
}
async function flow(flag) {
  await first();
  if (flag) await second();
  await third();
}
async function separate() {
  let result;
  result = await first();
  await second(result);
  await third();
}
async function suppressed() {
  // no-mistakes-disable-next-line no-sequential-independent-awaits -- prescribed order
  await first();
  await second();
  await third();
}
async function bareWrite() {
  let value;
  await (value = await first());
  await second(value);
  await third();
}
async function nestedUpdate() {
  let offset = 0;
  const value = await first(offset++);
  await second(offset);
  await third();
  return value;
}
async function updateInPattern() {
  let offset = 0;
  const { [offset++]: value } = await first();
  await second(offset);
  await third();
  return value;
}
async function shortCircuitGuard() {
  let enabled = false;
  async function enable() {
    await first();
    enabled = true;
  }
  await enable();
  await (enabled && second());
  await third();
}
async function route(params) {
  await params;
  await read();
  await refresh();
}
async function member(route) {
  await first();
  await route.params;
  await second();
}

import { expect, test } from "@playwright/test";

test("filters invoices", async ({ page }) => {
  await page.goto("/invoices");
  await page.getByRole("button", { name: "Overdue" }).click();
  await expect(page.getByRole("heading", { name: "Overdue invoices" })).toBeVisible();
});

test("opens the Juniper ledger", async ({ page }) => {
  await expect(async () => {
    await page.goto("/juniper");
    await page.getByRole("button", { name: "Open ledger" }).click();
    await expect(page.getByRole("heading", { name: "Juniper ledger" })).toBeVisible();
  }).toPass();
});
