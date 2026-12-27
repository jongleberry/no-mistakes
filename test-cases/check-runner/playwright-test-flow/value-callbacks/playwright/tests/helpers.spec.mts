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

declare function withCallbackOptions(opts: { onPage: (p: Page) => unknown }): Promise<void>;

function relay(_page: Page, opts: { onPage: (p: Page) => unknown }) {
  return opts;
}

test('unawaited helper returning record with formatter stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const opts = relay(page, { onPage: normalizeLabel as unknown as (p: Page) => unknown });
  console.log((opts.onPage as unknown as (s: string) => string)(' a '));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unawaited helper returning record with click callback awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const opts = relay(page, { onPage: clickAction });
  await withCallbackOptions(opts);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('escaped record returned by helper preserves callback on member read', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const opts = relay(page, { onPage: clickAction });
  console.log(opts);
  const extracted = opts.onPage;
  await extracted(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited record holding pending callback stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  const opts = relay(page, { onPage: pending as never });
  await opts;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const pages: Page[];
declare function visitRestricted(p: Page): Promise<void>;

async function returnDeferredInBranch(page: Page) {
  const pending = pages.map((p) => visitRestricted(p));
  if (labels.length > 0) {
    return pending;
  }
  return 'ok';
}

test('awaited branching helper returning deferred callback stays incomplete', async ({ page }) => {
  await returnDeferredInBranch(page);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
