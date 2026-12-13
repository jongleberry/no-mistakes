import { expect, test } from 'vitest';
import { open } from './shared/open';
import { lookup as read } from './relay/member.cjs';

test('resolves a forwarded member CommonJS callback beside the reader', () => {
  expect(open(read)).toBe('Reader');
});
