import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/detached.cjs';

test('resolves a detached CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
