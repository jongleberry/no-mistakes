import { test } from '@playwright/test';
import type { Page } from '@playwright/test';

let options = { path: '/recursive' };
options = { ...options };
let paths = ['/first'];
paths = [...paths];

async function open(page: Page, depth: number): Promise<void> {
  await page.goto(options.path);
  if (depth > 0) await open(page, depth - 1);
}

test('opens again', async ({ page }) => {
  await open(page, 2);
  for (const path of paths) await page.goto(path);
});
