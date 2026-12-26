import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('add', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (box.value += 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bit', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (box['value'] &= 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('increment', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (box.value++) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('decrement', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { value: { valueOf: () => act(sessionPage) } };
  const result = { n: (--box.value) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('ordinary increment', async ({ page }) => {
  const box = { value: 0 };
  const result = { n: box.value++ };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator all', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all({ *[Symbol.iterator]() { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator from', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Array.from({ *[Symbol.iterator]() { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: [...{ *[Symbol.iterator]() { act(sessionPage); } }] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator argument', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Math.max(...{ *[Symbol.iterator]() { act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { pending: Promise.all([act]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound iterator', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const values = { *[Symbol.iterator]() { act(sessionPage); } };
  const result = { pending: Promise.all(values) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bind direct', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { runner: { bind(fn: (page: Page) => unknown) { fn(sessionPage); } }, saved: act };
  box.runner.bind(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bind alias', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const box = { runner: { bind(fn: (page: Page) => unknown) { fn(sessionPage); } }, saved: act };
  const runner = box.runner; runner.bind(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored bound', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const bound = act.bind(null);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Object.is', async ({ page }) => {
  items.filter((p: Page) => Object.is(p, sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isNaN', async ({ page }) => {
  items.filter((p: Page) => Number.isNaN(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isFinite', async ({ page }) => {
  items.filter((p: Page) => Number.isFinite(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isInteger', async ({ page }) => {
  items.filter((p: Page) => Number.isInteger(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('predicate Number.isSafeInteger', async ({ page }) => {
  items.filter((p: Page) => Number.isSafeInteger(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
