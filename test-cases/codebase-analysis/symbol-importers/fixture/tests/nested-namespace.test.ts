import { shop } from '../src/barrel/namespace-nested';
import { expect, test } from 'vitest';

test('nested-namespace', () => {
  expect(shop.pricing.price(1)).toBeDefined();
});
