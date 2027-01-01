import { test } from "@playwright/test";
import { enter } from "./visit";
import { perform } from "./absent";

test("response predicate and same-page confirmation", async ({ page }) => {
  const tab = page;
  const done = tab.waitForResponse(r => r.request().method() === "POST" && r.ok());
  await enter(tab);
  await page.waitForURL("/unchecked");
  await tab.click("button");
  await done;
});

test("response predicate does not confirm navigation", async ({ page }) => {
  await page.waitForResponse(r => r.status() === 200 && r.request().method() === "GET");
  await enter(page);
  await page.click("button");
});

test("wrong event", async ({ page }) => {
  await page.waitForRequest(r => r.request().method() === "GET");
});

test("reassigned event", async ({ page }) => {
  await page.waitForResponse(r => {
    r = other;
    return r.request().method() === "GET";
  });
});

test("optional captured page action", async ({ page }) => {
  const tab = page;
  await page.waitForResponse(r => r.request().method() === "GET" && tab?.reload());
});

test("missing helper", async ({ page }) => {
  await perform(page, r => r.request().method() === "GET");
});

test("escaped event", async ({ page }) => {
  await page.waitForResponse(r => {
    const alias = r;
    alias.request = replacement;
    return r.request().method() === "POST";
  });
});

test("optional request", async ({ page }) => {
  await page.waitForResponse(r => r.request?.().method() === "GET");
});
