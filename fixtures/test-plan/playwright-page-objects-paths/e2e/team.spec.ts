import { test } from '@playwright/test';

test('opens a team member', async ({ page }) => {
  await page.goto(`/team/${process.env.MEMBER_ID}`);
});
