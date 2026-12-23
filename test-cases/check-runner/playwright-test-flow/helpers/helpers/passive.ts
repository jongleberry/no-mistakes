import { expect } from '@playwright/test';

export async function expectHeading(page, name) {
  await expect(page.getByRole('heading', { name })).toBeVisible();
}

export async function press(button) {
  await button.click();
}

export async function dismissBanner(page) {
  if (await page.getByRole('dialog').isVisible()) {
    await page.getByRole('button', { name: 'Accept' }).click();
  }
}

export async function closeToast(page) {
  try {
    await page.getByRole('button', { name: 'Close' }).click({ timeout: 100 });
  } catch {}
}

export async function waitIfAsked(page, wait) {
  if (wait) {
    await expect(page.locator('main')).toBeVisible();
  }
}

export async function log(page) {
  console.log(page.url());
}

export function heading(page) {
  return page.getByRole('heading');
}
