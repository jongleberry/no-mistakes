import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './relay/named.cjs';

test('resolves a forwarded named CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
