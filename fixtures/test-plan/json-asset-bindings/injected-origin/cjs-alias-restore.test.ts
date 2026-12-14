import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './replace/restore.cjs';

test('resolves the restore export alias beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
