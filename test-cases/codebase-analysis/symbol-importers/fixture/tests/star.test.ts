import { one } from '../src/barrel/use-star';
import { expect, test } from 'vitest';

test('star', () => {
  expect(one).toBeDefined();
});
