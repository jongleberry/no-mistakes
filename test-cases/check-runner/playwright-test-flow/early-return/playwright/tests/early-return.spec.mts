import { expect, test } from '../fixtures.mts';

declare const items: string[];
declare function loadData(): void;

test('if return before assertion', async ({ page, isMobile }) => {
  await page.goto('/orders');
  if (isMobile) return;
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('if return before click', async ({ page, isMobile }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  if (isMobile) return;
  await page.getByRole('button').click();
});

test('non-literal loop return before assertion', async ({ page }) => {
  await page.goto('/orders');
  for (const item of items) {
    if (item === 'stop') return;
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('non-literal loop return before click', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  for (const item of items) {
    if (item === 'stop') return;
  }
  await page.getByRole('button').click();
});

test('literal loop conditional return before assertion', async ({ page, isMobile }) => {
  await page.goto('/orders');
  for (const tab of ['Open', 'Closed']) {
    if (isMobile && tab === 'Open') return;
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('literal loop conditional return before click', async ({ page, isMobile }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  for (const tab of ['Open', 'Closed']) {
    if (isMobile && tab === 'Open') return;
  }
  await page.getByRole('button').click();
});

test('switch return before assertion', async ({ page }, testInfo) => {
  await page.goto('/orders');
  switch (testInfo.project.name) {
    case 'mobile':
      return;
    default:
      break;
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('switch return before click', async ({ page }, testInfo) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  switch (testInfo.project.name) {
    case 'mobile':
      return;
    default:
      break;
  }
  await page.getByRole('button').click();
});

test('try catch return before assertion', async ({ page }) => {
  await page.goto('/orders');
  try {
    loadData();
  } catch {
    return;
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('try catch return before click', async ({ page }) => {
  await page.goto('/orders');
  await expect(page.getByRole('heading')).toBeVisible();
  try {
    loadData();
  } catch {
    return;
  }
  await page.getByRole('button').click();
});

test('if throw stays clean', async ({ page, isMobile }) => {
  await page.goto('/orders');
  if (isMobile) throw new Error('skip');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('switch throw stays clean', async ({ page }, testInfo) => {
  await page.goto('/orders');
  switch (testInfo.project.name) {
    case 'mobile':
      throw new Error('skip');
    default:
      break;
  }
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
