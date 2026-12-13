import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/named.cjs';

test('resolves a named CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
