import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
import { inspect } from 'node:util';

test('symbol', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: JSON.stringify({ [Symbol.iterator]: { toJSON() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('length', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: Array.from({ get length() { return { valueOf() { return act(sessionPage); } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('depth', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ a: { b: { c: { d: { [inspect.custom]() { return 'shown'; } } } } } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('identity', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ same: { valueOf() { act(sessionPage); return 1; } } == {} });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('overwritten', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ value: ({ get x() { act(sessionPage); return 0; }, ...{ x: 1 } }).x });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('live getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ value: ({ get x() { act(sessionPage); return 0; }, ...{ y: 1 } }).x });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: JSON.stringify({ x: { toJSON() { return act(sessionPage); } } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('numeric', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: Array.from({ length: 0 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reachable', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ [inspect.custom]() { return 'shown'; } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('data replaces getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ value: ({ get x() { return act(sessionPage); }, x: 1 }).x });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('setter preserves getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  console.log({ value: ({ get x() { return act(sessionPage); }, set x(v) {} }).x });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol getter result', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: JSON.stringify({ get [Symbol.iterator]() { return { toJSON() { return act(sessionPage); } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('copy replaced getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { ...{ get x() { return act(sessionPage); }, ...{ x: 1 } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread reads source getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { ...{ get x() { return act(sessionPage); } }, x: 1 };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('string member', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const result = { data: JSON.stringify({ [Symbol.name]: { toJSON() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('local symbol', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 0; };
  const Symbol = { iterator: 'key' };
  const result = { data: JSON.stringify({ [Symbol.iterator]: { toJSON() { return act(sessionPage); } }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
