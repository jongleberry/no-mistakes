import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const sessionPage: Page;
declare const enabled: boolean;
declare function tag(parts: TemplateStringsArray, ...values: unknown[]): string;
declare function wrap(value: unknown): unknown;
declare function visit(p: Page): Promise<void>;
declare class Batch { constructor(value: unknown); }

test('nested fields', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { items: [{ value: act(sessionPage) }] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed key', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { [String(act(sessionPage))]: true };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed method', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { [String(act(sessionPage))]() {} };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('computed index', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [items[Number(act(sessionPage))]];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object spread', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { ...wrap(act(sessionPage)) as object };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array spread', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [...[act(sessionPage)]];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('tag substitution', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { text: tag`start ${act(sessionPage)}` };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('tag factory', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(act(sessionPage), tag)`start`];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sequence', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(act(sessionPage), 1)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('sequence target', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(0, act)(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conditional test', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [act(sessionPage) ? 1 : 0];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conditional arm', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: enabled ? act(sessionPage) : null };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('logical left', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [act(sessionPage) || enabled];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('logical right', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [enabled && act(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('coalescing', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [maybe ?? act(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { value: wrap(act(sessionPage)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('argument spread', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [wrap(...[act(sessionPage)])];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('constructor argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { value: new Batch(act(sessionPage)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('static field', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [class { static started = act(sessionPage); }];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('static block', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { Panel: class { static { act(sessionPage); } } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class computed key', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [class { [String(act(sessionPage))]() {} }];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('class heritage', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [class extends (act(sessionPage), Batch) {}];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('default argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [((value = act(sessionPage)) => value)()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('destructured default', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(function ({ value = act(sessionPage) }) { return value; })({})];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('immediate arrow', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(() => act(sessionPage))()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('immediate function', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { now: (function () { return act(sessionPage); })() };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('immediate constructor', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [new (class { constructor() { act(sessionPage); } })()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('immediate instance field', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [new (class { value = act(sessionPage); })()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('await', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [await act(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited container', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = await { started: act(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('optional call', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [act?.(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('argument to collection', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [sessionPage].map(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('collection in object', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { result: [sessionPage].map(p => act(p)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inline action', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [((p: Page) => p.reload())(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('fixture argument', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: visit(page) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested template', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = `start ${enabled && act(sessionPage)}`;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('tag target', async ({ page }) => {
  const act = (_parts: TemplateStringsArray, p: Page) => p.getByRole('button').click();
  const result = [act`start ${sessionPage}`];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('new target', async ({ page }) => {
  const act = function (p: Page) { p.getByRole('button').click(); };
  const result = [new act(sessionPage)];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored then called', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const start = () => act(sessionPage); const result = [start()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored arrow', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { run: () => act(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored function', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [function () { return act(sessionPage); }];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored method', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { run() { return act(sessionPage); } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored getter', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { get started() { return act(sessionPage); } };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored default', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [(value = act(sessionPage)) => value];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored async', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { run: async () => await act(sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored class', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [class { value = act(sessionPage); run() { return act(sessionPage); } }];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored static method', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [class { static run() { return act(sessionPage); } }];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [act];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored page call', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { run: () => visit(page) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored function in log', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = console.log(enabled && (() => act(sessionPage)));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('plain values', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { [String(enabled)]: [enabled && wrap(1), tag`x`] };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const items: string[];
declare const maybe: boolean | undefined;

test('stored async wrapper', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const start = async () => await act(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored fixture capture', async ({ page }) => {
  const start = () => visit(page);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored navigating function', async ({ page }) => {
  const start = (p: Page) => p.goto('/garden');
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager Promise executor', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: new Promise<void>(resolve => { act(sessionPage); resolve(); }) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('eager Array.from mapper', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { started: Array.from([sessionPage], p => act(p)) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('destructuring default in a loop header', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  for (const { start = act(sessionPage) } of [{}]) { console.log(start); }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('binding a callback stores it', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = { run: act.bind(null, sessionPage) };
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('invoking a bound callback', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const result = [act.bind(null, sessionPage)()];
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
