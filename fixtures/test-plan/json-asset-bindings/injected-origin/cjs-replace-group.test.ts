import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './replace/group.cjs';

test('resolves a group CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
