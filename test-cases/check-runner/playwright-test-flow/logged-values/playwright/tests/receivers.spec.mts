import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const enabled: boolean;

class Garden {
  constructor(readonly page: Page) {}
  find() { return this.page.goto('/orchard'); }
  trim() { return this.page.reload(); }
  toString() { return this.page.getByRole('button').click(); }
}

test('deferred find', async ({ page }) => {
  const run = (garden: Garden) => garden.find();
  const pending = run(new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred trim', async ({ page }) => {
  const run = (garden: Garden) => garden.trim();
  const pending = run(new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred toString', async ({ page }) => {
  const run = (garden: Garden) => garden.toString();
  const pending = run(new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('alias in callback', async ({ page }) => {
  const run = (garden: Garden) => { const alias = garden; return alias.find(); };
  const result = { started: run(new Garden(sessionPage)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('contextual parameter', async ({ page }) => {
  const run: (garden: Garden) => unknown = garden => garden.find();
  const result = run(new Garden(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('bound getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const result = obj.started;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const result = { active: obj.started };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('alias getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const alias = obj; const result = alias.started;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('destructure getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const { started } = obj;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const result = { ...obj };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('condition getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  if (obj.started) console.log(enabled);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('template getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const text = `${obj.started}`;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unread getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const obj = { get started() { return act(sessionPage); } };
  const alias = obj;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored callback member', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const obj = { start: act };
  const later = obj.start;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('value getter', async ({ page }) => {
  const obj = { get ready() { return enabled; } };
  const ready = obj.ready;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('primitive formatter', async ({ page }) => {
  const run = (label: string) => label.trim();
  const text = run(' Garden ');
  await text;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter returns a function without invoking it', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const obj = { get later() { return act; } };
  const stored = obj.later;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('getter and separate stored callback', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const obj = { act, get ready() { return enabled; } };
  const stored = obj.act;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const gardens: Garden[];

test('mapped page object with value method name', async ({ page }) => {
  const pending = gardens.map(garden => garden.find());
  await Promise.all(pending);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
