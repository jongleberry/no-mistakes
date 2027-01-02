import { expect, test } from './fixture.mts';
import {
  chainedOptionalComputed,
  computedBeforeOptional,
  keyFor,
  memberBeforeOptional,
  memberBeforeOptionalComputed,
  memberBeforeOptionalUrl,
  nestedMemberBeforeOptional,
  nonNullBeforeOptionalMember,
  nonNullComputedInChain,
  nonNullMemberInChain,
  nonNullTrailingChain,
  parenNonNullThenMember,
  parenNonNullThenMemberInChain,
  parenThenComputed,
  parenThenComputedInChain,
  parenThenMember,
  parenThenMemberInChain,
  parenThenOptionalMember,
  shortCircuitComputed,
  shortCircuitMember,
} from './helpers.mts';

test('crash: member before optional with omitted base', async ({ page }) => {
  await memberBeforeOptional(page);
});

test('crash: computed read before optional with omitted base', async ({ page }) => {
  await computedBeforeOptional(page);
});

test('crash: member before optional computed with omitted base', async ({ page }) => {
  await memberBeforeOptionalComputed(page);
});

test('crash: parenthesized chain followed by member', async ({ page }) => {
  await parenThenMember(page);
});

test('crash: parenthesized chain followed by member inside chain', async ({ page }) => {
  await parenThenMemberInChain(page);
});

test('crash: parenthesized chain followed by computed read', async ({ page }) => {
  await parenThenComputed(page);
});

test('crash: parenthesized chain followed by computed read inside chain', async ({ page }) => {
  await parenThenComputedInChain(page);
});

test('crash: non-optional member after optional hop on defined empty object', async ({ page }) => {
  await shortCircuitMember(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('crash: non-optional computed after optional hop on defined empty object', async ({ page }) => {
  await shortCircuitComputed(page, {}, 'url');
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: optional member chain stops early when base omitted', async ({ page }) => {
  await shortCircuitMember(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: optional computed chain stops early when base omitted', async ({ page }) => {
  await shortCircuitComputed(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: chained optional computed when omitted, empty, and present', async ({ page }) => {
  await chainedOptionalComputed(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: chained optional computed on empty object', async ({ page }) => {
  await chainedOptionalComputed(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: chained optional computed on present object', async ({ page }) => {
  await chainedOptionalComputed(page, { b: { url: '/home' } });
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: optional member chain on present object', async ({ page }) => {
  await shortCircuitMember(page, { b: { url: '/home' } });
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: optional computed chain on present object', async ({ page }) => {
  await shortCircuitComputed(page, { b: { url: '/home' } }, 'url');
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: parenthesized chain followed by optional member', async ({ page }) => {
  await parenThenOptionalMember(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: member before optional on present object', async ({ page }) => {
  await memberBeforeOptional(page, { nested: { label: 'Go' } });
});

test('crash: parenthesized chain with non-null followed by member', async ({ page }) => {
  await parenNonNullThenMember(page);
});

test('crash: parenthesized chain with non-null followed by member inside chain', async ({ page }) => {
  await parenNonNullThenMemberInChain(page);
});

test('crash: non-null between optional and member on defined empty object', async ({ page }) => {
  await nonNullMemberInChain(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: non-null between optional and member stops early when base omitted', async ({ page }) => {
  await nonNullMemberInChain(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: non-null between optional and member on present object', async ({ page }) => {
  await nonNullMemberInChain(page, { b: { url: '/home' } });
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: non-null after optional computed stops early when base omitted', async ({ page }) => {
  await nonNullComputedInChain(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: non-null before optional member when omitted', async ({ page }) => {
  await nonNullBeforeOptionalMember(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: non-null before optional member on empty object', async ({ page }) => {
  await nonNullBeforeOptionalMember(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: trailing non-null on optional chain when omitted', async ({ page }) => {
  await nonNullTrailingChain(page);
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('crash: missing nested member before optional on empty record', async ({ page }) => {
  await nestedMemberBeforeOptional(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('clean: missing member before optional on empty record short-circuits', async ({ page }) => {
  await memberBeforeOptionalUrl(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('cross-file computed key helper preserves findings', async ({ page }) => {
  const a = { url: '/home' };
  const url = a?.[await keyFor(page)] ?? '/home';
  await page.goto(url);
});
