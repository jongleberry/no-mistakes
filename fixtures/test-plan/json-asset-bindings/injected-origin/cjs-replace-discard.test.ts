import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './replace/discard.cjs';

test('resolves a discard CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
