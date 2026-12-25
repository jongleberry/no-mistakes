import { total } from '../src/barrel/use-namespace-mixed';
import { expect, test } from 'vitest';

test('use-namespace-mixed', () => {
  expect(total(1)).toBeDefined();
});
