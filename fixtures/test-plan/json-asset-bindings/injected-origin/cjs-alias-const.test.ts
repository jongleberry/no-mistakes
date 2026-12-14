import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/const.cjs';

test('resolves the const export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
