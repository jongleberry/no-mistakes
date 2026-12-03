import { test } from "@playwright/test";
import {
  defaultedExpect,
  expect as nonPlaywrightExpect,
  localObjExpect,
  missingExpect,
  missingNsExpect,
  reassignedExpect,
} from "./custom-expect";
import { expect as cyclicExpect } from "./cycle-a";
import defaultExpect from "./default-expect";
import {
  configuredExpect,
  destructuredExpect,
  expect,
  localAliasExpect,
  "stringExpect" as stringExpect,
} from "./fixtures";
import { expect as starExpect, nsExpect, relayedExpect } from "./fixtures-star";
import { expect as starCustomExpect } from "./star-custom";
import { expect as starPwExpect, mergeTests } from "./star-playwright";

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
  await page.goto("/defaulted");
  await defaultedExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/string-export");
  await stringExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/star-pw");
  await starPwExpect(page.getByRole("heading")).toBeVisible();
});

test("rejects non-Playwright custom expect", async ({ page }) => {
  await page.goto("/orders");
  await nonPlaywrightExpect(page.getByRole("heading")).toBeVisible();
});

test("rejects reassigned re-exported expect", async ({ page }) => {
  await page.goto("/settings");
  await reassignedExpect(page.getByRole("heading")).toBeVisible();
});

test("rejects cyclic, unresolved, object-destructured, and star custom expect", async ({
  page,
}) => {
  await page.goto("/cycle");
  await cyclicExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/missing");
  await missingExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/local-object");
  await localObjExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/star-custom");
  await starCustomExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/missing-ns");
  await missingNsExpect(page.getByRole("heading")).toBeVisible();
  await page.goto("/star-non-expect");
  await (mergeTests as unknown as typeof starPwExpect)(page.getByRole("heading")).toBeVisible();
});
