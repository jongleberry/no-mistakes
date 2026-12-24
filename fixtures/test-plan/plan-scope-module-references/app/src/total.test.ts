import { expect, test } from 'vitest';
import { total } from './total';

test('total', () => {
  expect(total(100)).toBe(121);
});
