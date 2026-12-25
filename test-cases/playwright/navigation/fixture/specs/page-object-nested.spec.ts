import { test } from '@playwright/test';
import { App } from '../pages';

test('opens billing', async ({ page }) => {
  const app = new App(page);
  await app.settings.openBilling();
});
