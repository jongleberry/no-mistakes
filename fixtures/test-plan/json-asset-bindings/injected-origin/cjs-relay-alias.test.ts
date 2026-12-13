import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './relay/alias.cjs';

test('resolves a forwarded alias CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
