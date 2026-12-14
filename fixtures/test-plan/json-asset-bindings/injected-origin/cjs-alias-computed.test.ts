import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/computed.cjs';

test('resolves the computed export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
