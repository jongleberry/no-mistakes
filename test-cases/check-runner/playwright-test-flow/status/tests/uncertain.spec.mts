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

test('aliased result', async ({ page }) => {
  const original = await page.goto('/garden');
  const reply = original;
  expect(reply?.status()).toBe(200);
});

test('fixture response', async ({ page, reply }) => {
  expect(reply?.status()).toBe(200);
});

test('nested receiver', async ({ page }) => {
  const reply = await panel.page.goto('/garden');
  expect(reply?.status()).toBe(200);
});

test('other page method', async ({ page }) => {
  const reply = await page.evaluate(read);
  expect(reply?.status()).toBe(200);
});

test('unknown promise', async ({ page }) => {
  const reply = await pending;
  expect(reply?.status()).toBe(200);
});

test('property read', async ({ page }) => {
  expect(panel.reply?.status()).toBe(200);
});
