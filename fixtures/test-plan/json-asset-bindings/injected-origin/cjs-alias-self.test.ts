import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/self.cjs';

test('resolves the self export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
