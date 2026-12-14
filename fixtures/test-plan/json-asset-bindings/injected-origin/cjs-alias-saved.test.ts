import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/saved.cjs';

test('resolves the saved export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
