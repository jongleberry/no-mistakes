import { expect, test } from './fixture.mts';
import {
  helperBinary,
  helperComputed,
  helperDefaultCall,
  helperDefaultObj,
  helperOptional,
  helperTernary,
} from './helpers.mts';

test('confirmed computed map, ternary, binary, unary, optional, logical', async ({ page }) => {
  const paths = { home: '/home' };
  const key = 'home';
  const mode = 'full';
  const ready = mode === 'full';
  const off = !ready;
  const title = off ? 'A' : 'B';
  const prefs = { label: 'Submit' };
  const label = prefs?.label ?? title;
  await page.goto(paths[key]);
  await expect(page.getByText(label)).toBeVisible();
  await page.getByRole('button').click();
});

test('confirmed helper suite', async ({ page }) => {
  await helperComputed(page, 'sm');
  await helperBinary(page, 'full');
  await expect(page.locator('main')).toBeVisible();
  await helperTernary(page, true);
  await helperOptional(page, { label: 'Go' });
  await helperDefaultObj(page);
});

test('confirmed supplied non-literal default', async ({ page }) => {
  await helperDefaultCall(page, '/home');
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('disallowed via computed map', async ({ page }) => {
  const paths = { bad: '/private/admin' };
  await page.goto(paths['bad']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('disallowed via primitive string concat', async ({ page }) => {
  const prefix = '/private';
  await page.goto(prefix + '/panel');
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('unchecked via helperBinary', async ({ page }) => {
  await helperBinary(page, 'full');
  await page.locator('button').click();
});

test('unchecked via supplied default', async ({ page }) => {
  await helperDefaultCall(page, '/home');
  await page.locator('button').click();
});
