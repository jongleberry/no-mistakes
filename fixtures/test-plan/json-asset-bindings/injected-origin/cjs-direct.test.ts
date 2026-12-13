import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './reader/direct.cjs';

test('resolves a direct CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
