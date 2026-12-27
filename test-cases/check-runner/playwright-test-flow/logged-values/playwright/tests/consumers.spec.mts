import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const items: Page[];

test('advance from', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance all', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Promise.all({ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance spread', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: [...{ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance entries', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries({ [Symbol.iterator]() { return { next() { act(sessionPage); return { done: true }; } }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('advance arrow', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]: () => ({ next: () => { act(sessionPage); return { done: true }; } }) }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inert method', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Array.from({ [Symbol.iterator]() { return { next() { return { done: true }; }, unused: act }; } }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry return 0', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ get 0() { return { toString() { return act(sessionPage); } }; } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('entry return 1', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: Object.fromEntries([{ get 1() { return { toString() { return act(sessionPage); } }; } }]) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write field', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ nested: { set started(value: number) { act(sessionPage); } } }).nested.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write array', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ([{ set started(value: number) { act(sessionPage); } }][0].started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write class', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: ((class { static nested = { set started(value: number) { act(sessionPage); } } }).nested.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write computed', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ nested: { set started(value: number) { act(sessionPage); } } })['nested'].started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write getter', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ get nested() { return { set started(value: number) { act(sessionPage); } }; } }).nested.started = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write other', async ({ page }) => {
  const act = (p: Page) => { p.reload(); return 1; };
  const result = { data: (({ nested: { set started(value: number) { act(sessionPage); } } }).nested.other = 1) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
