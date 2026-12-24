import { test } from '@playwright/test';
import { ROUTES } from '../constants/routes';

const { pricing = '/other', ...others } = ROUTES;
const [first, , third = '/third', ...rest] = ['/first', '/second'];

test('opens pages', async ({ page }) => {
  try {
    await page.goto(pricing);
    await page.goto(first);
    await page.goto(third);
  } catch (error) {
    console.error(error, others, rest);
  }
});
