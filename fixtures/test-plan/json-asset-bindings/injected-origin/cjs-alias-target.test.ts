import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/target.cjs';

test('resolves the target export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
