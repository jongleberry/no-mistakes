import { test, expect } from '@playwright/test';
import { logThenVisit, forward, visitAfterMethod, visitFixtureAfterLog, destructureAfterMethod } from '../helpers/handoff';

test('destructured after a hand off', async ({ page, context }) => {
  await logThenVisit(page, { url: '/a?x=1' });
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('destructured without a hand off', async ({ page, context }) => {
  await forward(page, { url: '/a?x=1' });
  await expect(page.locator('h1')).toBeVisible();
  await page.getByRole('button').click();
});

test('method of options holding the page', async ({ page, context }) => {
  await visitAfterMethod({ page });
});

test('options holding the page handed to a call', async ({ page, context }) => {
  await visitFixtureAfterLog({ page });
});

test('destructure after a method', async ({ page, context }) => {
  await destructureAfterMethod({ page });
});
