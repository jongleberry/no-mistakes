import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './replace/whole.cjs';

test('resolves a whole CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
