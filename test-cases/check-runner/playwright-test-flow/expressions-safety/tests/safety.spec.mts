import { expect, test } from './fixture.mts';
import { helperOpaqueProp } from './helpers.mts';

declare const user: { id: string };
declare const mutate: (value: any) => void;

const CLEAN_ROUTES: Record<string, string> = { home: '/home' };
const DOT_ROUTES: Record<string, string> = { home: '/home' };
const KEY_ROUTES: Record<string, string> = { home: '/home' };
const DEL_ROUTES: { home?: string } = { home: '/home' };
const NESTED_WRITE: { nested: { url: string } } = { nested: { url: '/home' } };
const NESTED_ESCAPE: { nested: { url: string } } = { nested: { url: '/home' } };
const FN_ROUTES: Record<string, string> = { home: '/home' };
const COMPOUND_ROUTES: Record<string, string> = { home: '/home' };
const DESTRUCT_ROUTES: Record<string, string> = { home: '/home' };
const UPDATE_ROUTES: any = { home: '/home' };
const FORIN_ROUTES: Record<string, string> = { home: '/home' };
const FOROF_ROUTES: Record<string, string> = { home: '/home' };
const ASSIGN_ROUTES: Record<string, string> = { home: '/home' };
const CALL_ROUTES: any = { home: '/home' };

DOT_ROUTES.home = '/private';
KEY_ROUTES['home'] = '/private';
delete DEL_ROUTES.home;
NESTED_WRITE.nested.url = '/private';
mutate(NESTED_ESCAPE.nested);
COMPOUND_ROUTES.home += '/x';
({ a: DESTRUCT_ROUTES.home } = { a: '/private' });
UPDATE_ROUTES.home++;
for (FORIN_ROUTES.home in { a: 1 }) {}
for (FOROF_ROUTES.home of ['/private']) {}
Object.assign(ASSIGN_ROUTES, { home: '/private' });
CALL_ROUTES.toString();

function poisonRoutes() {
  FN_ROUTES.home = '/private';
}

test('positive untouched flat const map', async ({ page }) => {
  await page.goto(CLEAN_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative dot write on const map', async ({ page }) => {
  await page.goto(DOT_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative computed write on const map', async ({ page }) => {
  await page.goto(KEY_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative delete on const map', async ({ page }) => {
  await page.goto(DEL_ROUTES['home'] ?? '/home');
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative nested write on const map', async ({ page }) => {
  await page.goto(NESTED_WRITE['nested']['url']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative nested escape on const map', async ({ page }) => {
  await page.goto(NESTED_ESCAPE['nested']['url']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative write inside another function', async ({ page }) => {
  poisonRoutes();
  await page.goto(FN_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative compound assignment on const map', async ({ page }) => {
  await page.goto(COMPOUND_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative destructuring assignment on const map', async ({ page }) => {
  await page.goto(DESTRUCT_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative update expression on const map', async ({ page }) => {
  await page.goto(UPDATE_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative for-in head on const map', async ({ page }) => {
  await page.goto(FORIN_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative for-of head on const map', async ({ page }) => {
  await page.goto(FOROF_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative Object.assign on const map', async ({ page }) => {
  await page.goto(ASSIGN_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative method call on const map', async ({ page }) => {
  await page.goto(CALL_ROUTES['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative non-record object literal with opaque default', async ({ page }) => {
  await helperOpaqueProp(page, { other: user.id });
  await expect(page.locator('main')).toBeVisible();
});

test('negative primitive passed to opaque property default', async ({ page }) => {
  await helperOpaqueProp(page, 'x' as any);
  await expect(page.locator('main')).toBeVisible();
});

test('negative nested local record escaped via outer', async ({ page }) => {
  const cfg = { nested: { url: '/home' } };
  const inner = cfg.nested;
  mutate(cfg);
  await page.goto(inner['url']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative local record escaped via array', async ({ page }) => {
  const paths = { home: '/home' };
  const list = [paths];
  mutate(list);
  await page.goto(paths['home']);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('negative Object.prototype key in optional chaining', async ({ page }) => {
  const obj = {};
  const url = (obj as any)?.toString ?? '/home';
  await page.goto(url);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});
