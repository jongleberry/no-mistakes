import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/detour.cjs';

test('resolves the detour export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
