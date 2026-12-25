import { pricing } from '../src/barrel/namespace';
import { expect, test } from 'vitest';

test('barrel-namespace', () => {
  expect(pricing.price(1)).toBeDefined();
});
