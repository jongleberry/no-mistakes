import { test } from '@playwright/test';
import { ROUTES } from '../constants/routes';

test('opens the new member', async ({ page, request }) => {
  const response = await request.post('/api/members');
  const { id } = await response.json();
  await page.goto(ROUTES.member(id));
});
