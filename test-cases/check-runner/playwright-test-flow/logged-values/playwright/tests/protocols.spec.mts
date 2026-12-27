import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('iterator doneTrue', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next: () => ({ get done() { act(sessionPage); return true; } }) }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator doneFalse', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { return { get done() { act(sessionPage); return true; } }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator valueTrue', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next: () => ({ done: false, get value() { return act(sessionPage); } }) }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator valueFalse', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { return { done: false, get value() { return act(sessionPage); } }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator finishedTrue', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next: () => ({ done: true, get value() { return act(sessionPage); } }) }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator finishedFalse', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { return { done: true, get value() { return act(sessionPage); } }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator otherTrue', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next: () => ({ done: true, get unused() { return act(sessionPage); } }) }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('iterator otherFalse', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { return { done: true, get unused() { return act(sessionPage); } }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol values', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.values({ get [Symbol.iterator]() { return act(sessionPage); }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol entries', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.entries({ get [Symbol.iterator]() { return act(sessionPage); }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol assign', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.assign({}, { get [Symbol.iterator]() { return act(sessionPage); }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: { ...{ get [Symbol.iterator]() { return act(sessionPage); }, x: 1 } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol json', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: JSON.stringify({ get [Symbol.iterator]() { return act(sessionPage); }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('symbol clone', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: structuredClone({ get [Symbol.iterator]() { return act(sessionPage); }, x: 1 }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own number', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number({ __proto__: { valueOf() { return act(sessionPage); } }, valueOf() { return 2; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own read', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: ({ __proto__: { get valueOf() { return act(sessionPage); } }, valueOf() { return 2; } }).valueOf };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('own call', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: ({ __proto__: { valueOf() { return act(sessionPage); } }, valueOf() { return 2; } }).valueOf() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity Number', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number(1, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity String', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: String(1, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity parseInt', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: parseInt(1, 10, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity Date.now', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Date.now( { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity Date.UTC', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Date.UTC(1, 2, 3, 4, 5, 6, 7, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity Math.max', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Math.max(1, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity String.fromCharCode', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: String.fromCharCode(1, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('arity parseFloat', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: parseFloat(1, { valueOf() { return act(sessionPage); } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager extra', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { n: Number(1, act(sessionPage)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
