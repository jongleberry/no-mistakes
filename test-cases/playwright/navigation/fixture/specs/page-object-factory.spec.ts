import { test } from '@playwright/test';
import { profiles } from '../pages';

test('edits the profile', async ({ page }) => {
  const { edit } = profiles.profilePage(page);
  await edit();
});
