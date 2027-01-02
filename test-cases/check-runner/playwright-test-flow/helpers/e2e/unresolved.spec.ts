import { test, expect } from '@playwright/test';
import { reassigned, generated, rest, mutable, hoisted, recurse, escapes, wrapped, helpers, destructures, computedDefault, pick, branchOnCall, normalizes, unpacks, replaceable } from '../helpers/unfollowable';
import * as nav from '../helpers/nav';
import { external } from 'external-helpers';
import { twice } from '../helpers/ambiguous';
import { missing } from '../helpers/missing';
import { open, openArrow } from '../helpers/nav';

test('reassigned parameter', async ({ page }) => {
  await reassigned(page, '/a');
});

test('generator', async ({ page }) => {
  await generated(page);
});

test('rest parameters', async ({ page }) => {
  await rest(page, '/a');
});

test('never-written let in helper', async ({ page }) => {
  await mutable(page);
});

test('hoisted declaration', async ({ page }) => {
  await hoisted(page);
});

test('recursion', async ({ page }) => {
  await recurse(page, '/a');
});

test('escaping page', async ({ page }) => {
  await escapes(page);
});

test('wrapped helper', async ({ page }) => {
  await wrapped(page);
});

test('object of functions', async ({ page }) => {
  await helpers.open(page);
});

test('destructured fixture', async ({ page }) => {
  await destructures(page);
});

test('computed default', async ({ page }) => {
  await computedDefault(page);
});

test('returned on a branch', async ({ page }) => {
  await pick(page, true);
});

test('condition that calls', async ({ page }) => {
  await branchOnCall(page);
});

test('options changed by a call', async ({ page }) => {
  await normalizes(page, { url: '/a' });
});

test('namespace member', async ({ page }) => {
  await nav.open(page, '/a');
});

test('package helper', async ({ page }) => {
  await external(page);
});

test('two candidates', async ({ page }) => {
  await twice(page);
});

test('missing module', async ({ page }) => {
  await missing(page);
});

test('unawaited helper', async ({ page }) => {
  open(page, '/a');
});

test('unawaited concise helper', async ({ page }) => {
  openArrow(page, '/a');
});

test('local value', async ({ page }) => {
  const run = external; await run(page);
});

test('destructuring declaration', async ({ page }) => {
  await unpacks(page, { url: '/a' });
});

test('never-written exported let helper', async ({ page }) => {
  await replaceable(page);
});

test('spread options', async ({ page }) => {
  await normalizes(page, { ...process.env });
});

test('method in options', async ({ page }) => {
  await normalizes(page, { url() { return '/a'; } });
});
