import { test, expect } from '@playwright/test';
import { probeRobots } from '../src/probe';

test('robots head', async () => {
  const res = await probeRobots();
  expect(res.ok).toBe(true);
});
