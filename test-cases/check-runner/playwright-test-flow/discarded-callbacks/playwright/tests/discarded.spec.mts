import type { Page } from '@playwright/test';
import { expect, test } from '@playwright/test';

declare const boats: Page[];
declare const pier: Page;
declare function dock(p: Page): Promise<void>;
declare function launch(...args: unknown[]): void;
declare const harbor: { launch: typeof launch };
declare class Ferry {
  constructor(...args: unknown[]);
}

test('discarded map', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.map(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded flatMap', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.flatMap(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded forEach', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.forEach(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded filter', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.filter(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded find', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.find(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded findIndex', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.findIndex(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded findLast', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.findLast(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded findLastIndex', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.findLastIndex(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded some', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.some(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded every', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.every(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded reduce', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.reduce((p) => { sail(p); return p; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded reduceRight', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.reduceRight((p) => { sail(p); return p; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded sort', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.sort((p) => { sail(p); return 0; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded toSorted', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  boats.toSorted((p) => { sail(p); return 0; });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded direct', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  sail(pier);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded plain', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded member', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  harbor.launch(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded constructor', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  new Ferry(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded inline', async ({ page }) => {
  launch((p: Page) => dock(p));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded function', async ({ page }) => {
  launch(function (p: Page) { return dock(p); });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded later argument', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch(1, sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded spread', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch(...[sail]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded record', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch({ sail });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded sequence', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch([sail]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded bound', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch(sail.bind(null));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded call', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  sail.call(null, pier);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded apply', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  sail.apply(null, [pier]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded extracted', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  launch({ sail }.sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded shadowed logger', async ({ page }) => {
  const console = { log: launch };
  const sail = (p: Page) => dock(p);
  console.log(sail);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread inside callback', async ({ page }) => {
  const fleet = [dock] as const;
  const sail = (p: Page) => [p].map(...fleet);
  sail(pier);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

async function steer(page: Page) {
  const sail = (p: Page) => dock(p);
  if (boats.length) {
    boats.map(sail);
  }
}

test('discarded in helper branch', async ({ page }) => {
  await steer(page);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('logging a call still evaluates it', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  console.log(boats.map(sail));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('promise aggregation', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  Promise.all([boats.map(sail)]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread in a stored invocation', async ({ page }) => {
  const fleet = [dock] as const;
  const sail = (p: Page) => [p].map(...fleet);
  const result = sail(pier);
  console.log(result);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('formatting and logging', async ({ page }) => {
  const sail = (p: Page) => dock(p);
  const trim = (s: string) => s.trim();
  const polish = (s: string) => trim(s);
  [' pier '].map(trim);
  [' pier '].map(polish);
  [' pier '].map((s) => stamp(s));
  launch(trim);
  new Ferry(trim);
  console.log(sail);
  console.log((p: Page) => p.getByRole('button').click());
  console.info({ sail });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare function stamp(label: string): string;
