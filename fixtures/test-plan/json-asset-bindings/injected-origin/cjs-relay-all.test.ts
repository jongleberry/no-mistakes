import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './relay/all.cjs';

test('resolves a forwarded all CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
