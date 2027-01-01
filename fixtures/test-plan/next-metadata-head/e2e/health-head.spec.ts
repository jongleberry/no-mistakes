import { test, expect } from '@playwright/test';
import { probeHealth } from '../src/probe';

test('health head', async () => {
  const res = await probeHealth();
  expect(res.ok).toBe(true);
});
