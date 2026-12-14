import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/reverse.cjs';

test('resolves the reverse export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
