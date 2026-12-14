import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './replace/group-alias.cjs';

test('resolves a group-alias CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
