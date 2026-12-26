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
