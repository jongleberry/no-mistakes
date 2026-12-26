import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { CatalogPage } from '../support/catalog-page.mts';

class CookieBanner {
  constructor(readonly page: Page) {}

  async accept() {
    await this.page.getByRole('button', { name: 'Accept' }).click();
  }

  async dismiss() {
    await this.page.getByRole('button', { name: 'Dismiss' }).click();
  }

  async status() {
    await this.page.goto('/consent');
    return 'closed';
  }
}

declare const sessionPage: Page;
declare const labels: string[];
declare function runWithPage(fn: (p: Page) => unknown): Promise<void>;

test('Object.freeze wrapping object literal with CookieBanner accept stays incomplete', async ({ page }) => {
  const accept = (p: Page) => Object.freeze({ banner: new CookieBanner(p) }).banner.accept();
  await accept(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('object literal member with CookieBanner accept stays incomplete', async ({ page }) => {
  await runWithPage((p) => ({ banner: new CookieBanner(p) }).banner.accept());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('array literal element with CookieBanner dismiss stays incomplete', async ({ page }) => {
  await runWithPage((p) => [new CookieBanner(p)][0].dismiss());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.assign wrapping CatalogPage open deferred stays incomplete', async ({ page }) => {
  const open = (p: Page) => Object.assign({}, { screen: new CatalogPage(p) }).screen.open();
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored Object.freeze container calling CookieBanner accept stays incomplete', async ({ page }) => {
  const accept = (p: Page) => {
    const wrapped = Object.freeze({ banner: new CookieBanner(p) });
    return wrapped.banner.accept();
  };
  await accept(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('for-of loop over constructed CookieBanner array calling dismiss stays incomplete', async ({ page }) => {
  const dismiss = (p: Page) => {
    for (const banner of [new CookieBanner(p)]) {
      return banner.dismiss();
    }
  };
  await runWithPage(dismiss);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('conditional expression selecting constructed CookieBanner status stays incomplete', async ({ page }) => {
  await runWithPage((p) => (labels.length > 0 ? new CookieBanner(p) : new CookieBanner(p)).status());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('non-constructed response parameter through Object.freeze status stays clean', async ({ page }) => {
  await page.waitForResponse((r) => Object.freeze({ response: r }).response.status() === 200);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare function runAssertion(assertion: unknown): Promise<void>;

test('callback capturing PendingAssertion toPass stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const assertion = expect(() => act(sessionPage));
  const retry = () => assertion.toPass();
  await retry();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred callback capturing PendingAssertion toPass stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const assertion = expect(() => act(sessionPage));
  const retry = () => assertion.toPass();
  const pending = retry();
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('callback capturing negated PendingAssertion toPass stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const negated = expect(() => act(sessionPage)).not;
  const retry = () => negated.toPass();
  await retry();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('PendingAssertion passed to awaited helper stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const assertion = expect(() => act(sessionPage));
  await runAssertion(assertion);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited safe matcher on PendingAssertion stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  await expect(normalizeLabel).toBeDefined();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare function visitRestricted(p: Page): Promise<void>;
declare function seed(data: unknown): Promise<void>;
declare const rows: Array<{ tags: string[] }>;

test('extracted toPass matcher from PendingAssertion awaited stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const retry = expect(() => act(sessionPage)).toPass;
  await retry();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('extracted toThrow matcher from PendingAssertion unawaited stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const check = expect(() => act(sessionPage)).toThrow;
  check();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('inline arrow map on tracked handle array navigating deferred stays incomplete', async ({ page }) => {
  const open = (p: Page) => Promise.all([p].map((item) => item.goto('/restricted')));
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('non-inline callback passed to map on tracked handle array deferred stays incomplete', async ({ page }) => {
  const open = (p: Page) => Promise.all([p].map(visitRestricted));
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('function expression mapping constructed CookieBanner array calling accept stays incomplete', async ({ page }) => {
  const open = (p: Page) => [new CookieBanner(p)].map(function (b) { return b.accept(); });
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited negated safe matcher on PendingAssertion stays clean', async ({ page }) => {
  const normalizeLabel = (label: string) => label.trim();
  await expect(normalizeLabel).not.toBeUndefined();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('nested sync map formatter, map(String), and zero-arg sort before awaited seed stay clean', async ({ page }) => {
  await seed(rows.map((r) => r.tags.map((t) => t.trim())));
  await seed(rows.map((r) => r.tags.map(String)));
  await seed(rows.map((r) => r.tags.sort()));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('map identity on tracked handle array navigating deferred stays incomplete', async ({ page }) => {
  const open = (p: Page) => [p].map((item) => item)[0].goto('/restricted');
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('slice on tracked handle array navigating deferred stays incomplete', async ({ page }) => {
  const open = (p: Page) => [p].slice(0)[0].goto('/restricted');
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('map identity on constructed CookieBanner array calling accept stays incomplete', async ({ page }) => {
  const accept = (p: Page) => [new CookieBanner(p)].map((b) => b)[0].accept();
  await runWithPage(accept);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('chained primitive status read on response callback stays clean', async ({ page }) => {
  await page.waitForResponse((r) => r.status().toString().startsWith('2'));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const pages: Page[];

test('page-object callback parameter calling open deferred stays incomplete', async ({ page }) => {
  const open = (s: CatalogPage) => s.open();
  const pending = open(new CatalogPage(sessionPage));
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('page-object callback parameter calling open discarded stays incomplete', async ({ page }) => {
  const open = (s: CatalogPage) => s.open();
  open(new CatalogPage(sessionPage));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded click callback invocation stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  act(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded forEach invoking click callback stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  pages.forEach(act);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('discarded forEach invoking helper callback stays incomplete', async ({ page }) => {
  const open = (p: Page) => visitRestricted(p);
  pages.forEach(open);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unawaited unused click callback binding stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  const unused = act(sessionPage);
  console.log(unused);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('unawaited discarded expect toPass stays incomplete', async ({ page }) => {
  const act = (p: Page) => p.getByRole('button').click();
  expect(() => act(sessionPage)).toPass();
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('long chained sync value formatter stays clean and linear', async ({ page }) => {
  const normalize = (s: string) =>
    s
      .trim().trim().trim().trim().trim().trim().trim().trim()
      .trim().trim().trim().trim().trim().trim().trim().trim()
      .trim().trim().trim().trim().trim().trim().trim().trim()
      .trim().trim().toLowerCase();
  await seed(labels.map(normalize));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
