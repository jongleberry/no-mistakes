import { test } from '@playwright/test';
test('p', async ({ page }) => { await page.goto('/'); await page.getByTestId('publish').click(); });
