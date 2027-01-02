import { expect, test } from './fixture.mts';
import {
  helperBadObjDefault,
  helperEmptyObj,
  helperNested,
  helperOptionalEscaped,
  helperOptionalOnBox,
  helperReadDeep,
  helperReadProto,
  helperReadStaticMember,
  helperReturnBool,
} from './helpers.mts';

declare const flag: boolean;
declare const unknownVal: any;
declare const mutate: (value: any) => void;

test('positive expressions and static edges', async ({ page }) => {
  const _eqNum = 1 === 1;
  const _neqNum = 1 !== 2;
  const _eqBool = true === true;
  const _eqUndef = undefined === undefined;
  const _eqMix = 1 === ('1' as any);
  const _eqUnk = unknownVal === 'a';
  const _addNum = 1 + 2;
  const _subNum = 2 - 1;
  const _gtNum = 2 > 1;
  const _or = 'a' || 'b';
  const _and = true && 'ok';
  const _coal = undefined ?? 'ok';
  const _mText = flag ? '/home' : '/home';
  const _mNum = flag ? 1 : 1;
  const _mBool = flag ? true : true;
  const _mUndef = flag ? undefined : undefined;
  const _t = typeof 'x';
  const deep = { a: { b: 'Go' } };
  const _l1 = deep?.a?.b;
  const _l2 = deep?.a.b;
  const _l3 = 'abc'?.length;
  const _l4 = undefined?.x;
  const esc = { label: 'x' };
  mutate(esc);
  const _el = esc?.label;
  const opts = flag ? { trial: false } : { trial: false };
  console.log(_eqNum, _neqNum, _eqBool, _eqUndef, _eqMix, _eqUnk, _addNum, _subNum, _gtNum, _or, _and, _coal, _mText, _mNum, _mBool, _mUndef, _t, _l1, _l2, _l3, _l4, _el);
  await page.goto(({ home: '/home' })['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click(opts);
  await helperEmptyObj(page);
  await helperNested(page, { nested: { label: 'Go' } });
});

test('positive return bool helper', async ({ page }) => {
  const b = await helperReturnBool(page);
  console.log(b);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('positive static member helper', async ({ page }) => {
  await helperReadStaticMember(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('positive escaped optional in helper', async ({ page }) => {
  await helperOptionalEscaped(page, mutate);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative computed key absent', async ({ page }) => {
  await page.goto(({ a: '/home' })[undefined]);
});

test('negative coercing binary unknown', async ({ page }) => {
  const bad = unknownVal > 1;
  console.log(bad);
});

test('negative unsupported unary', async ({ page }) => {
  const n = +flag;
  console.log(n);
});

test('negative conditional effect in alternate', async ({ page }) => {
  const r = flag ? 'ok' : await page.goto('/home');
  console.log(r);
});

test('negative optional member on fixture box', async ({ page }) => {
  const box = { p: page };
  const x = box?.p;
  console.log(x);
});

test('negative optional member on fixture box in helper', async ({ page }) => {
  await helperOptionalOnBox(page);
});

test('negative non-empty object pattern default', async ({ page }) => {
  await helperBadObjDefault(page);
});

test('negative deep static const', async ({ page }) => {
  await helperReadDeep(page);
});

test('negative proto static const', async ({ page }) => {
  await helperReadProto(page);
});
