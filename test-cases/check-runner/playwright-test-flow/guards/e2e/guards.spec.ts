import { expect } from "@playwright/test";
import { test, popupEvent, buildRegistrar, confirmPopup, Dialog } from "../support";

test("conditional", process.env.MODE ? async ({ page }) => page.goto("/") : async () => {});

const register = await buildRegistrar();
register("bound", async ({ page }) => {
  await page.goto("/");
});
(await buildRegistrar())("inline", async ({ page }) => {
  await page.goto("/");
});

test("unresolved popup", async ({ page }) => {
  const popup = await page.waitForEvent(popupEvent);
  await popup.goto("/");
});

test("unrelated event", async ({ page }) => {
  const request = await page.waitForEvent("request");
  await request.response();
});

test("unused result", async ({ page }) => {
  await page.waitForEvent(popupEvent);
});

test("unresolved popup passed to helper", async ({ page }) => {
  const popup = await page.waitForEvent(popupEvent);
  await confirmPopup(popup);
});

test("unresolved popup passed to constructor", async ({ page }) => {
  const popup = await page.waitForEvent(popupEvent);
  const dialog = new Dialog(popup);
  await dialog.confirm();
});

test("known non-popup passed to helper and constructor", async ({ page }) => {
  const download = await page.waitForEvent("download");
  await confirmPopup(download);
  const dialog = new Dialog(download);
  await dialog.confirm();
});

test("same frame @smoke", async ({ page }) => {
  await page.goto("/");
  const frame = page.frameLocator("#panel");
  await expect(frame.getByText("Ready").and(frame.getByRole("heading"))).toBeVisible();
});

test("mixed frames @smoke", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByText("Ready").or(page.frameLocator("#panel").getByRole("heading"))).toBeVisible();
});

test("different frames @smoke", async ({ page }) => {
  await page.goto("/");
  await expect(page.frameLocator("#left").getByText("Ready").and(page.frameLocator("#right").getByRole("heading"))).toBeVisible();
});

test("nested frames @smoke", async ({ page }) => {
  await page.goto("/");
  const left = page.frameLocator("#outer").frameLocator("#panel");
  const right = page.frameLocator("#outer").frameLocator("#panel");
  await expect(left.getByText("Ready").or(right.getByRole("heading"))).toBeVisible();
});

test("bound content frame @smoke", async ({ page }) => {
  await page.goto("/");
  const frame = page.locator("#panel").contentFrame();
  await expect(frame.getByText("Ready").and(frame.getByRole("heading"))).toBeVisible();
});
