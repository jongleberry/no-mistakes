import { test } from '@playwright/test';
import { openLobby } from 'company-navigation';

test('opens the lobby', async ({ page }) => {
  await openLobby(page);
});
