import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { CatalogPage } from '../support/catalog-page.mts';

declare const labels: string[];
declare const sessionPage: Page;

async function openCatalog(page: Page) {
  await page.goto('/catalog');
}

async function returnPending(page: Page) {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  return pending;
}

async function returnPendingInBranch(page: Page) {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  if (labels.length > 0) {
    return pending;
  }
  return 'ok';
}

test('awaited helper without pending callback stays clean', async ({ page }) => {
  await openCatalog(page);
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited helper returning pending callback stays incomplete', async ({ page }) => {
  await returnPending(page);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited branching helper returning pending callback stays incomplete', async ({ page }) => {
  await returnPendingInBranch(page);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited page-object method returning pending callback stays incomplete', async ({ page }) => {
  const screen = new CatalogPage(page);
  await screen.runPending();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
