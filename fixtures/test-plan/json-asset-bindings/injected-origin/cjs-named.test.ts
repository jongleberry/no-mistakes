import { expect, test } from 'vitest';
import { open } from './shared/open';
import { read as lookup } from './reader/named.cjs';

test('resolves a named CommonJS callback beside the reader', () => {
  expect(open(lookup)).toBe('Reader');
});
