import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './replace/pick.cjs';

test('resolves a pick CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
