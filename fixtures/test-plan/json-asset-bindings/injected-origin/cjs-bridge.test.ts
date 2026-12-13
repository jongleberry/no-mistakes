import { expect, test } from 'vitest';
import { open } from './shared/open';
import { read } from './bridge';

test('resolves a bridge CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
