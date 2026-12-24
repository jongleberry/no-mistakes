import { test } from '@playwright/test';
import type { Page } from '@playwright/test';

const open = (page: Page, path = '/list') => page.goto(path);

test('opens the list', async ({ page, isMobile }) => {
  await open(page, (isMobile && '/list/short') || undefined);
});
