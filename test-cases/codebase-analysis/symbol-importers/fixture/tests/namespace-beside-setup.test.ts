import { expect, test } from 'vitest';

test('namespace beside setup', async () => {
  const { prices } = await import('../src/barrel/namespace-beside-setup');
  expect(prices.price(1)).toBeDefined();
});
