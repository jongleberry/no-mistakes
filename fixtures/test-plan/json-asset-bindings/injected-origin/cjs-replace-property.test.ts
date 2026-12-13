import { expect, test } from 'vitest';
import { open } from './shared/open';
import read from './replace/property.cjs';

test('resolves a property CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Local');
});
