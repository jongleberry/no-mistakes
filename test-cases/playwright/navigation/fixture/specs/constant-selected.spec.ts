import { test } from '@playwright/test';

const area = process.env.AREA;
let path: string;
switch (area) {
  case 'shop':
    path = '/shop';
    break;
  default:
    path = '/blog';
}
const paths = { mobile: '/m', desktop: '/d' };
const list = ['/one', '/two'];

test('opens pages', async ({ page, isMobile }) => {
  await page.goto(path);
  await page.goto(isMobile ? paths.mobile : paths['desktop']);
  await page.goto(list[1]);
  await page.goto((console.log(area), '/comma'));
  await page.goto(isMobile && '/and');
});
