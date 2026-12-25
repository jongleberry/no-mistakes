import { pricing } from '../src/barrel/namespace-passed-on';
import { expect, test } from 'vitest';

test('barrel-namespace-passed-on', () => {
  expect(pricing.price(1)).toBeDefined();
});
