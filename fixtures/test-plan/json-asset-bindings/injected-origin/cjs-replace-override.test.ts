import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/override.cjs';

test('resolves a override CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
