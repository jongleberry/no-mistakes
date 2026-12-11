import { expect, test } from 'vitest';

test('formats an identifier', () => {
  const caption = (value: string) => value.toUpperCase();
  expect(caption('kiln.banner')).toBe('KILN.BANNER');
});
