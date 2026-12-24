import { expect, test } from 'vitest';
import { label } from './label';

test('label', () => {
  expect(label(' oak ')).toBe('oak');
});
