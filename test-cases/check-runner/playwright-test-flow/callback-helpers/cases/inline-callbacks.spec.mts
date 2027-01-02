import { expect, test } from "@playwright/test";
import {
  captureThenRun,
  catchCallback,
  conditionalCallback,
  forwardOnce,
  forwardReturn,
  loopCallback,
  raceCallback,
  retryCallback,
  returnOnce,
  runOnce,
  shadowedRun,
  storeCallback,
  storeOptionCallback,
  twiceCallback,
  unawaitedCallback,
} from "./helpers.mts";

declare function externalRun(fn): Promise<void>;

test("local arrow helper follows an inline callback", async ({ page }) => {
  const runLocal = async (fn) => fn();
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await runLocal(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("helper awaiting its callback follows the callback", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await runOnce(async () => {
    await page.reload();
  });
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("helper returning its callback follows the callback", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await returnOnce(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("forwarded callback follows both helpers", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await forwardOnce(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("returned forwarding chain follows the callback", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await forwardReturn(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("const-bound callback alias is followed", async ({ page }) => {
  const reload = async () => {
    await page.reload();
  };
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await runOnce(reload);
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("shadowed callback parameter does not count as use", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await shadowedRun(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("followed callback navigations count toward the limit", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await runOnce(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.reload();
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("external callback helper stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await externalRun(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("stored callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await storeCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("looped callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await loopCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("retried callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await retryCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("raced callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await raceCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("caught callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await catchCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("conditional callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await conditionalCallback(() => page.reload(), true);
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("callback called twice stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await twiceCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("unawaited callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await unawaitedCallback(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("object-wrapped callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await storeOptionCallback({ fn: () => page.reload() });
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});

test("captured callback stays incomplete", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator("main")).toBeVisible();
  await captureThenRun(() => page.reload());
  await expect(page.locator("main")).toBeVisible();
  await page.locator("button").click();
});
