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

test('element index', async ({ page }) => {
  const run = (items: Garden[]) => items[0].find();
  const pending = run(gardens);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element generic', async ({ page }) => {
  const run = (items: Array<Garden>) => items[0].trim();
  const pending = run(gardens);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element at', async ({ page }) => {
  const run = (items: Garden[]) => items.at(0)!.find();
  const pending = run(gardens);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element nested', async ({ page }) => {
  const run = (items: Garden[][]) => items[0][0].find();
  const pending = run([gardens]);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element local literal', async ({ page }) => {
  const run = (items: Garden) => [items][0].find();
  const pending = run(new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element array from', async ({ page }) => {
  const run = (items: Garden[]) => Array.from(items)[0].find();
  const pending = run(gardens);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('element element mapper', async ({ page }) => {
  const run = (items: Garden[]) => items.map(item => item.find());
  const pending = run(gardens);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter literal', async ({ page }) => {
  const act = (p: Page) => p.reload();
  console.log({ ...{ get started() { return act(sessionPage); } } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter nested', async ({ page }) => {
  const act = (p: Page) => p.reload();
  console.info([{ ...{ get started() { return act(sessionPage); } } }]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter choice', async ({ page }) => {
  const act = (p: Page) => p.reload();
  console.log({ ...(enabled ? { get started() { return act(sessionPage); } } : {}) });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter bound', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const source = { get started() { return act(sessionPage); } }; console.log({ ...source });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter outside log', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const result = { ...{ get started() { return act(sessionPage); } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter inert', async ({ page }) => {
  const act = (p: Page) => p.reload();
  console.log({ get started() { return act(sessionPage); } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread getter method', async ({ page }) => {
  const act = (p: Page) => p.reload();
  console.log({ ...{ start() { return act(sessionPage); } } });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

class Report {
  constructor(readonly page: Page) {}
  toJSON() { this.page.reload(); return {}; }
  toString() { this.page.reload(); return 'report'; }
  valueOf() { this.page.reload(); return 1; }
  get data() { this.page.reload(); return 1; }
}

test('conversion json', async ({ page }) => {
  const run = (item: Report) => JSON.stringify(item);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion pretty', async ({ page }) => {
  const run = (item: Report) => JSON.stringify(item, null, 2);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion nested', async ({ page }) => {
  const run = (item: Report) => JSON.stringify({ item });
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion array', async ({ page }) => {
  const run = (item: Report) => JSON.stringify([item]);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion string', async ({ page }) => {
  const run = (item: Report) => String(item);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion number', async ({ page }) => {
  const run = (item: Report) => Number(item);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion values', async ({ page }) => {
  const run = (item: Report) => Object.values(item);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion entries', async ({ page }) => {
  const run = (item: Report) => Object.entries(item);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion clone', async ({ page }) => {
  const run = (item: Report) => structuredClone(item);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conversion parse', async ({ page }) => {
  const run = (item: Report) => JSON.parse(item as unknown as string);
  await run(new Report(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('plain typed collection', async ({ page }) => {
  const run = (items: string[]) => items[0].trim();
  const text = run([' Garden ']);
  await text;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('serialize ordinary record', async ({ page }) => {
  const run = (row: { title: string }) => JSON.stringify(row);
  const text = run({ title: 'Garden' });
  await text;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('log a getter without reading it', async ({ page }) => {
  const act = (p: Page) => p.reload();
  const source = { get started() { return act(sessionPage); } };
  console.info(source, [source], { source });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write direct', async ({ page }) => {
  const run = (text: string, garden: Garden) => {
    const box: { item: string | Garden } = { item: text };
    box.item = garden;
    return box.item.find();
  };
  const pending = run('', new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write alias', async ({ page }) => {
  const run = (text: string, garden: Garden) => {
    const box: { item: string | Garden } = { item: text };
    const alias = box; alias.item = garden;
    return box.item.find();
  };
  const pending = run('', new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write computed', async ({ page }) => {
  const run = (text: string, garden: Garden) => {
    const box: { item: string | Garden } = { item: text };
    box['item'] = garden;
    return box.item.find();
  };
  const pending = run('', new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write destructure', async ({ page }) => {
  const run = (text: string, garden: Garden) => {
    const box: { item: string | Garden } = { item: text };
    [box.item] = [garden];
    return box.item.find();
  };
  const pending = run('', new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('write plain', async ({ page }) => {
  const run = (text: string, garden: Garden) => {
    const box: { item: string | Garden } = { item: text };
    box.item = text;
    return box.item.find();
  };
  const pending = run('', new Garden(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reduce object', async ({ page }) => {
  const labels: string[] = ['x'];
  const ignored = labels.reduce((acc, _) => (acc.toString(), acc), garden);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reduce text', async ({ page }) => {
  const labels: string[] = ['x'];
  const ignored = labels.reduce((acc, _) => (acc.toString(), acc), '');
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reduceRight object', async ({ page }) => {
  const labels: string[] = ['x'];
  const ignored = labels.reduceRight((acc, _) => (acc.toString(), acc), garden);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('reduceRight text', async ({ page }) => {
  const labels: string[] = ['x'];
  const ignored = labels.reduceRight((acc, _) => (acc.toString(), acc), '');
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const garden: Garden;
