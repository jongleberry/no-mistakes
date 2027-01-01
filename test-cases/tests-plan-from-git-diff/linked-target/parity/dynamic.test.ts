import { expect, test } from 'vitest';
test('dynamic', async () => {
  const mod = await import('./alias/price');
  expect(mod.price).toBe(1);
});
