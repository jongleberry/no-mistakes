import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { CatalogPage } from '../support/catalog-page.mts';

declare const labels: string[];
declare const items: Page[];
declare const sessionPage: Page;
declare const api: { send(payload: unknown): Promise<void> };
declare function seed(data: unknown): Promise<void>;
declare function visitRestricted(p: Page): Promise<void>;

class DataBag {
  constructor(readonly data: unknown) {}
}

async function getFormattedLabels(page: Page) {
  await page.goto('/catalog');
  const formatted = labels.map((l) => l.trim());
  return formatted;
}

test('awaited call receiving inline mapped value stays clean', async ({ page }) => {
  await seed(labels.map((l) => l.trim()));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited calls receiving stored formatted value, container, new, and member call stay clean', async ({ page }) => {
  const ids = labels.map((l) => l.trim());
  await seed(ids);
  const payload = { data: ids };
  await seed(payload);
  const bag = new DataBag(ids);
  await api.send(bag);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Promise.resolve, Promise.all, and await on synchronous formatted values stay clean', async ({ page }) => {
  const normalize = (l: string) => l.trim();
  await Promise.resolve(normalize(' x '));
  await Promise.all(labels.map((l) => l.trim()));
  const formatted = normalize(' x ');
  await Promise.all([formatted]);
  await formatted;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited helper and page-object method returning formatted values stay clean', async ({ page }) => {
  await getFormattedLabels(page);
  const screen = new CatalogPage(page);
  await screen.getFormattedLabels();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited Promise.all mapping a click callback stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await Promise.all(items.map(clickAction));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred helper-calling callback awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => visitRestricted(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
