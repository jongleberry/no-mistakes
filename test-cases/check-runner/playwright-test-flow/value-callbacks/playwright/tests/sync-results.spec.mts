import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { CatalogPage } from '../support/catalog-page.mts';

declare const labels: string[];
declare const items: Page[];
declare const sessionPage: Page;
declare const api: { send(payload: unknown): Promise<void> };
declare function seed(data: unknown): Promise<void>;
declare function visitRestricted(p: Page): Promise<void>;

class DataBag {
  constructor(readonly data: unknown) {}
}

async function getFormattedLabels(page: Page) {
  await page.goto('/catalog');
  const formatted = labels.map((l) => l.trim());
  return formatted;
}

test('awaited call receiving inline mapped value stays clean', async ({ page }) => {
  await seed(labels.map((l) => l.trim()));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited calls receiving stored formatted value, container, new, and member call stay clean', async ({ page }) => {
  const ids = labels.map((l) => l.trim());
  await seed(ids);
  const payload = { data: ids };
  await seed(payload);
  const bag = new DataBag(ids);
  await api.send(bag);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Promise.resolve, Promise.all, and await on synchronous formatted values stay clean', async ({ page }) => {
  const normalize = (l: string) => l.trim();
  await Promise.resolve(normalize(' x '));
  await Promise.all(labels.map((l) => l.trim()));
  const formatted = normalize(' x ');
  await Promise.all([formatted]);
  await formatted;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited helper and page-object method returning formatted values stay clean', async ({ page }) => {
  await getFormattedLabels(page);
  const screen = new CatalogPage(page);
  await screen.getFormattedLabels();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited Promise.all mapping a click callback stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await Promise.all(items.map(clickAction));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred helper-calling callback awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => visitRestricted(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const counts: number[];

async function getSerializedLabels(page: Page) {
  await page.goto('/catalog');
  return labels.map((l) => JSON.stringify(l));
}

test('awaited plain and member calls receiving built-in mapped values stay clean', async ({ page }) => {
  await seed(labels.map((l) => String(l)));
  await seed(labels.map((l) => Number(l)));
  await seed(labels.map((l) => Boolean(l)));
  await seed(labels.map((l) => encodeURIComponent(l)));
  await seed(counts.map((n) => Math.round(n)));
  await seed(counts.map((n) => Number.isFinite(n)));
  await api.send(labels.map((l) => JSON.stringify(l)));
  await api.send(labels.map((l) => Array.isArray(l)));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('containers, new, Promise.all, Promise.resolve, and await on built-in mapped values stay clean', async ({ page }) => {
  const toJson = (l: string) => JSON.stringify(l);
  const encoded = labels.map((l) => encodeURIComponent(l));
  const payload = { data: encoded, serialized: labels.map(toJson) };
  await seed(payload);
  await api.send([encoded]);
  const bag = new DataBag(encoded);
  await api.send(bag);
  await Promise.resolve(toJson('x'));
  await Promise.all(labels.map((l) => String(l)));
  const serialized = toJson('x');
  await Promise.all([serialized]);
  await serialized;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('helper, page-object, and test returns with built-in mapped values stay clean', async ({ page }) => {
  await getSerializedLabels(page);
  const screen = new CatalogPage(page);
  await screen.getSerializedLabels();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
  return labels.map((l) => String(l));
});

test('shadowed String built-in awaited later stays incomplete', async ({ page }) => {
  const String = visitRestricted;
  const open = (p: Page) => String(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shadowed JSON.stringify built-in awaited later stays incomplete', async ({ page }) => {
  const JSON = { stringify: visitRestricted };
  const open = (p: Page) => JSON.stringify(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('non-builtin unshadowed Promise.resolve wrapping tracked param stays incomplete', async ({ page }) => {
  const wrap = (p: Page) => Promise.resolve(p);
  const pending = wrap(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('JSON.stringify with null replacer and JSON.parse stay clean', async ({ page }) => {
  await seed(labels.map((l) => JSON.stringify(l, null, 2)));
  await seed(labels.map((l) => JSON.parse(l)));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shadowed console.log awaited later stays incomplete', async ({ page }) => {
  const console = { log: visitRestricted };
  const open = (p: Page) => console.log(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred page popup listener registration awaited later stays incomplete', async ({ page }) => {
  const listen = (p: Page) => p.on('popup', (popup) => popup.goto('/restricted'));
  const registered = listen(sessionPage);
  await registered;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('JSON.stringify with replacer callback awaited later stays incomplete', async ({ page }) => {
  const serialize = (p: Page) =>
    JSON.stringify([p], (_key, value) => {
      if (value === p) {
        value.getByRole('button').click();
        return null;
      }
      return value;
    });
  const pending = serialize(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred page-object call from inline new awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => new CatalogPage(p).open();
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred page-object call from stored and assigned new awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => {
    const first = new CatalogPage(p);
    let second: CatalogPage;
    second = first;
    return second.open();
  };
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred waitForEvent promise chain awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => p.waitForEvent('popup').then((popup) => popup.goto('/restricted'));
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
