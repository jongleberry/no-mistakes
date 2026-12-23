import { expect } from '@playwright/test';
import { test } from '../support';
import { readUrl } from '../helpers/cross-file';
import { log } from 'external-logger';

test('navigation through a locator in the test', async ({ page }) => {
  await readUrl(page);
  await page.getByRole('link').page().goto('/a?x=1');
});

test('confirmed through a locator', async ({ page }) => {
  await readUrl(page);
  const link = page.getByRole('link');
  await page.goto('/a');
  await expect(link.page()).toHaveURL('/a');
  await link.click();
});

test('waited through a locator', async ({ page }) => {
  await readUrl(page);
  const link = page.getByRole('link');
  await link.page().goto('/a');
  await link.page().waitForURL('/a');
  await link.click();
});

test('logged through a locator', async ({ page }) => {
  const link = page.getByRole('link');
  await log(link.page());
});
