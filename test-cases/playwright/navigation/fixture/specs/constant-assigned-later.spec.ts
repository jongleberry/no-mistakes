import { test } from '@playwright/test';

let path;
let count = 0;
let first = '';
let second = '';
[first, second] = process.argv;
path ??= '/later';
if (process.env.CI) path = '/later/ci';

test('opens a page', async ({ page }) => {
  for (let index = 0; index < 2; index++) {
    count++;
    await page.goto(path);
  }
});
