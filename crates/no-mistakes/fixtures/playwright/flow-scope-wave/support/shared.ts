import { expect, test as base } from "@playwright/test";
import type { Page } from "@playwright/test";

export const test = base.extend({});

export async function openHome(page: Page) {
  await page.goto("/");
}

export async function assertReady(page: Page) {
  await expect(page.getByText("ok")).toBeVisible();
}
