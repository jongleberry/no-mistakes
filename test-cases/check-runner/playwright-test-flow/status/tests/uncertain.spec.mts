import { expect, test } from './fixture.mts';
import { visit } from './missing.mts';

test('unknown response', async ({ page }) => {
  const reply = await visit(page);
  expect(reply?.status()).toBe(200);
});

test('shadow', async ({ page }) => {
  const reply = await page.goto('/garden');
  {
    const reply = custom();
    expect(reply?.status()).toBe(200);
  }
});

test('escape', async ({ page }) => {
  const reply = await page.goto('/garden');
  const alias = reply;
  change(alias);
  expect(reply?.status()).toBe(200);
});

test('reassigned', async ({ page }) => {
  let reply = await page.goto('/garden');
  reply = custom();
  expect(reply?.status()).toBe(200);
});

test('conditional', async ({ page }) => {
  const reply = choice ? await page.goto('/garden') : custom();
  expect(reply?.status()).toBe(200);
});

test('optional invocation', async ({ page }) => {
  const reply = await page.goto('/garden');
  expect(reply?.status?.()).toBe(200);
});

test('unknown page', async ({ page }) => {
  const tab = custom();
  const reply = await tab.goto('/garden');
  expect(reply?.status()).toBe(200);
});
