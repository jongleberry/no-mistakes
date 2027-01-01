import { expect, test } from 'vitest';
test('require', () => {
  const mod = require('./alias/price');
  expect(mod.price).toBe(1);
});
