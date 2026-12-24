import { expect, test } from '@playwright/test';
import { ROUTES } from './support/routes';

test('opens pricing', async ({ page }) => {
  await page.goto(ROUTES.pricing);
  await expect(page.getByRole('heading')).toHaveText('Pricing');
});
