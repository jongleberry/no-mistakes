import { expect, test } from 'vitest';
import { open } from './shared/open';
import * as api from './reader/named.cjs';

test('resolves a namespace CommonJS callback beside the reader', () => {
  expect(open(api['read'])).toBe('Reader');
});
