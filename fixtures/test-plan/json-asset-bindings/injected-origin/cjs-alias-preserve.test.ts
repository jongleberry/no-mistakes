import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/preserve.cjs';

test('resolves the preserve export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
