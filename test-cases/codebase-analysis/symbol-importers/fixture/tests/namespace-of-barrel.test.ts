import * as barrel from '../src/barrel/namespace';
import { expect, test } from 'vitest';

test('namespace-of-barrel', () => {
  expect(barrel.pricing.price(1)).toBeDefined();
});
