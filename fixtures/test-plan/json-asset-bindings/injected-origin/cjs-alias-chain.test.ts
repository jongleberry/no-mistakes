import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/chain.cjs';

test('resolves the chain export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
