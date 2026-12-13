import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './relay/chain.cjs';

test('resolves a forwarded chain CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
