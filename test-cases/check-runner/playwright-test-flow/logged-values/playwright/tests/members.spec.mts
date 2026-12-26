import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const enabled: boolean;

test('object callee', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [({ go: act }).go(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array callee', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [[act][0](sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object method', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ go() { return act(sessionPage); } }.go()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inline arrow member', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ go: () => act(sessionPage) }.go()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ get go() { return act(sessionPage); } }.go];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('static method call', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(class { static run() { act(sessionPage); } }).run()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('literal callback as method', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ go: (p: Page) => p.reload() }.go(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('chained promise', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [Promise.resolve(sessionPage).then(p => act(p))];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object control', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ get go() { return act(sessionPage); }, name: 1 }.name];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored class log', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = console.log(enabled && class { field = act(sessionPage); });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unselected method', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ go: act, skip: () => true }.skip()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unselected array element', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [[act, () => true][1]()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored static field', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [class { static go = () => act(sessionPage); }];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('immediate default page', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(function (p: Page = sessionPage) { return p.reload(); })()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed object', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ go: act }["go"](sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread literal', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ ...{ go: act } }.go(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class static getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(class { static get go() { return act(sessionPage); } }).go];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(enabled ? [act] : [act])[0](sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unselected callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [enabled ? () => act(sessionPage) : () => true];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('method parameter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ go(p: Page) { return p.reload(); } }.go(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class constructor parameter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [new (class { constructor(p: Page) { p.reload(); } })(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [{ get go() { return act(sessionPage); } }["go"]];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('static function field invoked', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(class { static go = act; }).go(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread callback selected', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [[...[act]][0](sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('copying the array does not invoke the stored callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [[act].slice()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
