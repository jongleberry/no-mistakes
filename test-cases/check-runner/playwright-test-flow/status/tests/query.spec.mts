import { expect as verify, test } from './fixture.mts';
import { expect as missing } from './missing.mts';

test('query assertion', async ({ page }) => {
  const color = 'red';
  await page.goto('/garden');
  await verify(page).toHaveURL(url => url.searchParams.get('color') === color);
  await page.locator('button').click();
});

test('query without action', async ({ page }) => {
  await page.goto('/garden');
  await verify(page).toHaveURL(url => url.searchParams.get('color') === 'red');
});

test('unresolved assertion', async ({ page }) => {
  await page.goto('/garden');
  await missing(page).toHaveURL(url => url.searchParams.get('color') === 'red');
});

test('unknown receiver', async ({ page, panel }) => {
  await page.goto('/garden');
  await verify(panel).toHaveURL(url => url.searchParams.get('color') === 'red');
});

test('effect in comparison', async ({ page }) => {
  await page.goto('/garden');
  await verify(page).toHaveURL(url => url.searchParams.get('color') === change(page));
});

test('effect in key', async ({ page }) => {
  await page.goto('/garden');
  await verify(page).toHaveURL(url => url.searchParams.get(change(page)) === 'red');
});

test('shadowed matcher', async ({ page, verify }) => {
  await page.goto('/garden');
  await verify(page).toHaveURL(url => url.searchParams.get('color') === 'red');
});

test('destructured query', async ({ page }) => {
  await verify(page).toHaveURL(({ searchParams }) => searchParams.get('color') === change(page));
});

test('no URL parameter', async ({ page }) => {
  await verify(page).toHaveURL(() => change(page));
});

test('default URL parameter', async ({ page }) => {
  await verify(page).toHaveURL((url = change(page)) => url.searchParams.get('color') === 'red');
});

test('optional read', async ({ page }) => {
  await verify(page).toHaveURL(url => url.searchParams?.get('color') === change(page));
});

test('different receiver', async ({ page }) => {
  await verify(page).toHaveURL(url => change(page).searchParams.get('color') === 'red');
});

test('indirect read', async ({ page }) => {
  await verify(page).toHaveURL(url => change(page) === 'red');
});

test('direct method', async ({ page }) => {
  await verify(page).toHaveURL(url => url.get('color') === 'red');
});

test('conditional result', async ({ page }) => {
  await verify(page).toHaveURL(url => choice ? change(page) : false);
});
