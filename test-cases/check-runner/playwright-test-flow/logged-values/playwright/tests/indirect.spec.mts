import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { readTitle } from '../support/indirect.mts';

async function local(page: Page) { return await readTitle(page); }

test('logged local helper', async ({ page }) => {
  await page.goto('/catalog');
  console.log(await local(page));
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
