import { eight } from '../src/barrel/use-namespace-behind-star';
import { expect, test } from 'vitest';

test('use-namespace-behind-star', () => {
  expect(eight()).toBeDefined();
});
