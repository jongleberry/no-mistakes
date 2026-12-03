import { test } from "@playwright/test";
import { expect as nonPlaywrightExpect, reassignedExpect } from "./custom-expect";
import defaultExpect from "./default-expect";
import {
  configuredExpect,
  destructuredExpect,
  expect,
  localAliasExpect,
} from "./fixtures";
import { expect as starExpect, nsExpect, relayedExpect } from "./fixtures-star";

test("accepts re-exported Playwright expect", async ({ page }) => {
  await page.goto("/orders");
  await expect(page.getByRole("heading")).toHaveText("Orders");
});

test("accepts configured, aliased, destructured, default, and relayed Playwright expect", async ({
  page,
}) => {
  await page.goto("/settings");
  await configuredExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/orders");
  await localAliasExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/account");
  await destructuredExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/billing");
  await starExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/profile");
  await relayedExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/default");
  await defaultExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/namespace");
  await nsExpect(page.getByRole("heading")).toBeVisible();
});

test("rejects non-Playwright custom expect", async ({ page }) => {
  await page.goto("/orders");
  await nonPlaywrightExpect(page.getByRole("heading")).toBeVisible();
});

test("rejects reassigned re-exported expect", async ({ page }) => {
  await page.goto("/settings");
  await reassignedExpect(page.getByRole("heading")).toBeVisible();
});
