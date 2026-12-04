import { expect, type Page } from "@playwright/test";

export async function openExternal(page: Page) {
  await page.goto("/orders");
}

export async function assertExternal(page: Page) {
  await expect(page.getByRole("heading")).toBeVisible();
}

export async function unrelatedExternal() {}

export { expect };

export async function assertExternalOptions({ page }: { page: Page }) {
  await expect(page.getByRole("heading")).toBeVisible();
}
