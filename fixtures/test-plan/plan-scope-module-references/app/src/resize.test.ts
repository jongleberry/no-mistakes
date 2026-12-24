import { expect, test } from 'vitest';
import { resize } from './resize';

test('resize', () => {
  expect(resize()).toBeDefined();
});
