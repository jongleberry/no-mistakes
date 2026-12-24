import { price } from '../src/barrel';
import { expect, test } from 'vitest';

test('barrel', () => {
  expect(price).toBeDefined();
});
