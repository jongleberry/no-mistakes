import type { Browser, Page, Response } from '@playwright/test';
import { expect, test } from '../fixtures.mts';

declare const labels: string[];
declare const sessionPage: Page;
declare function formatBatch(opts: { format: (label: string) => string }): string;
declare function visitRestricted(p: Page): Promise<void>;
declare function withSessionPage(browser: Browser, fn: (p: Page) => unknown): Promise<void>;
declare function queueHook(fn: (p: Page) => unknown): void;
declare function runCallbacks(fns: Array<(p: Page) => unknown>): Promise<void>;
declare function withCallbackOptions(opts: { onPage: (p: Page) => unknown }): Promise<void>;

test('waitForResponse status predicate stays clean', async ({ page }) => {
  await page.waitForResponse(
    (r) => r.url().includes('/api/catalog') && r.status() === 200,
  );
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('waitForResponse ok predicate stays clean', async ({ page }) => {
  await page.waitForResponse((r) => r.url().includes('/api/catalog') && r.ok());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('waitForRequest method predicate stays clean', async ({ page }) => {
  await page.waitForRequest(
    (req) => req.url().includes('/api/catalog') && req.method() === 'POST',
  );
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dialog accept and dismiss listeners stay clean', async ({ page }) => {
  page.on('dialog', async (dialog) => {
    await dialog.accept();
  });
  page.once('dialog', async (dialog) => {
    await dialog.dismiss();
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound response predicate in waitForResponse stays clean', async ({ page }) => {
  const isCatalogOk = (r: Response) => r.url().includes('/api/catalog') && r.status() === 200;
  await page.waitForResponse(isCatalogOk);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound concise formatter in map stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  console.log(labels.map(normalizeLabel));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound block formatter and unawaited options stay clean', async ({ page }) => {
  const formatCode = (label: string) => {
    return label.trim().toLowerCase();
  };
  const normalizeLabel = (label: string) => label.trim();
  console.log(labels.map(formatCode));
  const opts = { format: normalizeLabel };
  console.log(formatBatch(opts));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('waitForResponse callback navigating via frame stays incomplete', async ({ page }) => {
  await page.waitForResponse(async (r) => {
    await r.frame().goto('/restricted');
    return true;
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('waitForResponse callback clicking via frame stays incomplete', async ({ page }) => {
  await page.waitForResponse(async (r) => {
    await r.frame().getByRole('button').click();
    return true;
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dialog listener navigating via page stays incomplete', async ({ page }) => {
  page.on('dialog', async (dialog) => {
    await dialog.page().goto('/restricted');
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('dialog listener clicking via page stays incomplete', async ({ page }) => {
  page.on('dialog', async (dialog) => {
    await dialog.page().getByRole('button').click();
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound callback returning helper call when awaited stays incomplete', async ({ browser, page }) => {
  const openRestricted = (p: Page) => visitRestricted(p);
  await withSessionPage(browser, openRestricted);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound concise click callback when awaited stays incomplete', async ({ browser, page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await withSessionPage(browser, clickAction);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound block click callback when awaited stays incomplete', async ({ browser, page }) => {
  const clickBlock = (p: Page) => {
    p.getByRole('button').click();
  };
  await withSessionPage(browser, clickBlock);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound goto callback even unawaited stays incomplete', async ({ page }) => {
  const goRestricted = (p: Page) => p.goto('/restricted');
  queueHook(goRestricted);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound async click callback even unawaited stays incomplete', async ({ page }) => {
  const actAsync = async (p: Page) => {
    await p.getByRole('button').click();
  };
  queueHook(actAsync);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound callback awaited directly stays incomplete', async ({ page }) => {
  const openRestricted = (p: Page) => visitRestricted(p);
  await openRestricted(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound callback awaited via call stays incomplete', async ({ page }) => {
  const openRestricted = (p: Page) => visitRestricted(p);
  await openRestricted.call(null, sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound callback in awaited array stays incomplete', async ({ page }) => {
  const openRestricted = (p: Page) => visitRestricted(p);
  await runCallbacks([openRestricted]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound callback in awaited options object stays incomplete', async ({ page }) => {
  const openRestricted = (p: Page) => visitRestricted(p);
  await withCallbackOptions({ onPage: openRestricted });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound url reader on popup listener stays incomplete', async ({ page }) => {
  const readUrl = (p: Page) => p.url();
  page.on('popup', readUrl);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter via bind in map stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const boundNormalize = normalizeLabel.bind(null);
  console.log(labels.map(boundNormalize));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback via bind awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const boundClick = clickAction.bind(null);
  await boundClick(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound callback awaited via apply stays incomplete', async ({ page }) => {
  const openRestricted = (p: Page) => visitRestricted(p);
  await openRestricted.apply(null, [sessionPage]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter wrapped in callback in map stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const wrappedNormalize = (label: string) => normalizeLabel(label);
  console.log(labels.map(wrappedNormalize));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback wrapped in callback awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const wrappedClick = () => clickAction(sessionPage);
  await wrappedClick();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback captured in unawaited async wrapper stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const wrappedAsync = async () => {
    await clickAction(sessionPage);
  };
  queueHook(wrappedAsync);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback awaited in branch condition stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  if (await clickAction(sessionPage)) {
    console.log('clicked');
  }
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter extracted from object stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const opts = { normalizeLabel };
  const extracted = opts.normalizeLabel;
  console.log(labels.map(extracted));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback extracted from object awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const opts = { clickAction };
  const extracted = opts.clickAction;
  await extracted(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback destructured from object awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const opts = { clickAction };
  const { clickAction: extracted } = opts;
  await extracted(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter result passed as data argument stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const formatted = labels.map(normalizeLabel);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toHaveText(formatted);
  await page.getByRole('button').click();
});

test('const-bound click callback pending promise awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback stored promise in Promise.all stays incomplete', async ({ browser, page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = withSessionPage(browser, clickAction);
  await Promise.all([pending]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback call then awaited stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await clickAction.call(null, sessionPage).then(() => {});
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in unawaited Promise.all awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const batch = Promise.all([clickAction(sessionPage)]);
  await batch;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter in unawaited Promise.all stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const batch = Promise.all([labels.map(normalizeLabel)]);
  console.log(batch);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in awaited Promise.resolve stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await Promise.resolve(clickAction(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in awaited Promise.race stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await Promise.race([clickAction(sessionPage)]);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in unawaited Promise.resolve awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const wrapped = Promise.resolve(clickAction(sessionPage));
  await wrapped;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback pending promise passed to awaited helper stays incomplete', async ({ browser, page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await withSessionPage(browser, clickAction(sessionPage) as never);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback pending promise passed to expect resolves stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await expect(clickAction(sessionPage)).resolves.toBeUndefined();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback pending promise passed to expect poll stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await expect.poll(() => clickAction(sessionPage)).toBeUndefined();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback pending promise destructured from object stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  const box = { pending };
  const { pending: extracted } = box;
  await extracted;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback passed to page.evaluate stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = page.evaluate(clickAction);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter result in Promise.resolve and action stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const formatted = labels.map(normalizeLabel);
  const batch = Promise.resolve(formatted);
  console.log(batch);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toHaveText(formatted);
  await page.getByRole('textbox').fill(normalizeLabel(' query '));
});

test('const-bound click callback in awaited new Promise stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await new Promise<void>((resolve) => {
    clickAction(sessionPage).then(resolve);
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in stored new Promise awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = new Promise<void>((resolve) => {
    clickAction(sessionPage).then(resolve);
  });
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback constructed with new and awaited stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const ClickCtor = clickAction as unknown as new (p: Page) => Promise<void>;
  await new ClickCtor(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound formatter result in new RegExp stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  const pattern = new RegExp(normalizeLabel('Catalog'));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toHaveText(pattern);
  await page.getByRole('button').click();
});

test('const-bound click callback pending promise returned by test stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
  return pending;
});

test('const-bound click callback pending promise returned inside branch stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = clickAction(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
  if (labels.length > 0) {
    return pending;
  }
});

test('const-bound formatter with plain return value stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  console.log(labels.map(normalizeLabel));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
  return 'done';
});

test('awaited expect toEqual on formatted array stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  expect(normalizeLabel).toBeDefined();
  await expect(labels.map((label) => label.trim())).toEqual(['Catalog']);
  await expect(labels.map((label) => label.trim())).not.toEqual(['Other']);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in awaited expect toPass stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await expect(() => clickAction(sessionPage)).toPass();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in stored expect toPass awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = expect(() => clickAction(sessionPage)).toPass();
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in awaited expect not toPass stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await expect(() => clickAction(sessionPage)).not.toPass();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in stored expect not toPass awaited later stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  const pending = expect(() => clickAction(sessionPage)).not.toPass();
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in unawaited expect not toThrow stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  expect(() => clickAction(sessionPage)).not.toThrow();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('const-bound click callback in awaited expect not toThrowError stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await expect(() => clickAction(sessionPage)).not.toThrowError();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
