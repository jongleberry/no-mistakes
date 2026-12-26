import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('inherited number', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ __proto__: { valueOf: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: String({ __proto__: { toString() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited unary', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: +{ __proto__: { valueOf: () => act(sessionPage) } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited json', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ __proto__: { toJSON: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inherited other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Number({ __proto__: { open: () => act(sessionPage) } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getOwnPropertyNames', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyNames({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getOwnPropertySymbols', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertySymbols({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getOwnPropertyDescriptors', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyDescriptors({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection isFrozen', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.isFrozen({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection isSealed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.isSealed({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection isExtensible', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.isExtensible({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection keys', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.keys({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection getPrototypeOf', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getPrototypeOf({ toString: () => act(sessionPage), get code() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reflection eager', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.getOwnPropertyNames({ code: act(sessionPage) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('field read', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } }).tools.read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('field reload', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } }).tools.reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed read', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } })['tools'].read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed reload', async ({ page }) => {
  const result = { n: ({ tools: { read: () => 1, reload: (p: Page) => p.reload() } })['tools'].reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array read', async ({ page }) => {
  const result = { n: [{ read: () => 1, reload: (p: Page) => p.reload() }][0].read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array reload', async ({ page }) => {
  const result = { n: [{ read: () => 1, reload: (p: Page) => p.reload() }][0].reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('mixed read', async ({ page }) => {
  const result = { n: ({ tools: [{ read: () => 1, reload: (p: Page) => p.reload() }] }).tools[0].read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('mixed reload', async ({ page }) => {
  const result = { n: ({ tools: [{ read: () => 1, reload: (p: Page) => p.reload() }] }).tools[0].reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread read', async ({ page }) => {
  const result = { n: ({ ...{ tools: { read: () => 1, reload: (p: Page) => p.reload() } } }).tools.read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread reload', async ({ page }) => {
  const result = { n: ({ ...{ tools: { read: () => 1, reload: (p: Page) => p.reload() } } }).tools.reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class read', async ({ page }) => {
  const result = { n: (class { static tools = { read: () => 1, reload: (p: Page) => p.reload() } }).tools.read() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class reload', async ({ page }) => {
  const result = { n: (class { static tools = { read: () => 1, reload: (p: Page) => p.reload() } }).tools.reload(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
