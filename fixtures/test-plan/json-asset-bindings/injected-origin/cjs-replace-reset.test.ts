import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/reset.cjs';

test('resolves a reset CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
