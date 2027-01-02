import { expect, test } from './fixture.mts';
import { helperDefaultCall } from './helpers.mts';

declare const unknownKey: any;
declare const unknownBase: any;
declare const unknownUrl: any;
declare const externalMap: Record<string, string>;
declare const flag: boolean;
declare const custom: () => any;
declare const mutate: (value: any) => void;

test('computed on page', async ({ page }) => {
  const action = 'goto';
  await page[action]('/home');
});

test('computed with unknown key', async ({ page }) => {
  const paths = { home: '/home' };
  await page.goto(paths[unknownKey]);
});

test('computed on external object', async ({ page }) => {
  await page.goto(externalMap['home']);
});

test('computed on escaped map', async ({ page }) => {
  const paths = { home: '/home' };
  mutate(paths);
  await page.goto(paths['home']);
});

test('computed on getter object', async ({ page }) => {
  const map = {
    get home() {
      page.locator('button').click();
      return '/home';
    },
  };
  await page.goto(map['home']);
});

test('coercing binary with unknown operand', async ({ page }) => {
  const url = unknownBase + '/home';
  await page.goto(url);
});

test('ternary with navigation', async ({ page }) => {
  const r = flag ? await page.goto('/home') : custom();
  console.log(r);
});

test('ternary returning fixture', async ({ page, context }) => {
  const otherPage = await context.newPage();
  const target = flag ? page : otherPage;
  await target.goto('/home');
});

test('ternary allowed vs disallowed url', async ({ page }) => {
  const url = flag ? '/home' : '/private';
  await page.goto(url);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('logical right arm navigates', async ({ page }) => {
  flag && await page.goto('/home');
});

test('optional read on getter', async ({ page }) => {
  const o = {
    get label() {
      page.locator('button').click();
      return 'x';
    },
  };
  const x = o?.label;
  console.log(x);
});

test('optional read on tracked page', async ({ page }) => {
  const x = page?.url;
  console.log(x);
});

test('optional read on custom fixture', async ({ page, prefs }: any) => {
  const x = prefs?.label;
  await page.goto('/home');
  await expect(page.getByText(x)).toBeVisible();
  await page.locator('button').click();
});

test('omitted non-literal default', async ({ page }) => {
  await helperDefaultCall(page);
});

test('unknown arg to non-literal default', async ({ page }) => {
  await helperDefaultCall(page, unknownUrl);
});
