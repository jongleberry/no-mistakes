import { expect, test } from './fixture.mts';
import {
  crashAfterNonExitingIf,
  crashTryFinally,
  guardEarlyReturn,
  guardEarlyThrow,
  guardHelperCall,
  guardIfChainComputed,
  guardIfChainMember,
  guardIfNestedRecord,
  guardIfOpts,
  guardLogicalAnd,
  guardLogicalCoalesce,
  guardLogicalOr,
  guardLoopBody,
  guardSwitchOpts,
  guardTernaryAlternate,
  guardTernaryConsequent,
  guardTryCatch,
  missingFieldFallbackDisallowed,
  optionalComputedDisallowed,
  plainUnguardedMember,
  uncalledCallback,
} from './guarded-helpers.mts';

test('clean: if guard around absent member', async ({ page }) => {
  await guardIfOpts(page);
});

test('clean: if guard around missing nested record field', async ({ page }) => {
  await guardIfNestedRecord(page, {});
});

test('clean: if guard around non-optional chain member', async ({ page }) => {
  await guardIfChainMember(page, {});
});

test('clean: if guard around non-optional chain computed', async ({ page }) => {
  await guardIfChainComputed(page, {});
});

test('clean: switch arm reading absent member', async ({ page }) => {
  await guardSwitchOpts(page, 'b');
});

test('clean: ternary consequent reading absent member', async ({ page }) => {
  await guardTernaryConsequent(page);
});

test('clean: ternary alternate reading absent member', async ({ page }) => {
  await guardTernaryAlternate(page);
});

test('clean: logical and reading absent member', async ({ page }) => {
  await guardLogicalAnd(page);
});

test('clean: logical or reading absent member', async ({ page }) => {
  await guardLogicalOr(page, 'Submit');
});

test('clean: logical coalesce reading absent member', async ({ page }) => {
  await guardLogicalCoalesce(page, 'Submit');
});

test('clean: loop body reading absent member', async ({ page }) => {
  await guardLoopBody(page);
});

test('clean: try/catch reading absent member', async ({ page }) => {
  await guardTryCatch(page);
});

test('clean: helper read after conditional early return', async ({ page }) => {
  await guardEarlyReturn(page);
});

test('clean: helper read after conditional early throw', async ({ page }) => {
  await guardEarlyThrow(page);
});

test('clean: test body read after conditional early return', async ({ page }) => {
  const opts = ({} as { nested?: { label?: string } })?.nested;
  if (!opts) return;
  await page.getByText(opts.label).click();
});

test('clean: test body read after conditional early throw', async ({ page }) => {
  const opts = ({} as { nested?: { label?: string } })?.nested;
  if (!opts) throw new Error('missing');
  await page.getByText(opts.label).click();
});

test('clean: guarded call to helper with unguarded read', async ({ page }) => {
  await guardHelperCall(page);
});

test('clean: uncalled callback reading absent member', async ({ page }) => {
  await uncalledCallback(page);
});

test('crash: unguarded plain member read without optional chaining', async ({ page }) => {
  await plainUnguardedMember(page);
});

test('crash: try/finally without catch reading absent member', async ({ page }) => {
  await crashTryFinally(page);
});

test('crash: unguarded read after non-exiting if', async ({ page }) => {
  await crashAfterNonExitingIf(page, false);
});

test('finding: missing plain record field takes coalesce fallback', async ({ page }) => {
  await missingFieldFallbackDisallowed(page, {});
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});

test('finding: optional computed read reaches disallowed target', async ({ page }) => {
  await optionalComputedDisallowed(page, { b: '/private/admin' });
  await expect(page.locator('main')).toBeVisible();
  await page.locator('button').click();
});
