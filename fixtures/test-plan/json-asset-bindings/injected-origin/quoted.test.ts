import { expect, test } from 'vitest';
import { load as read } from './shared/load';

test('the callback resolves from the test', async () => {
  const catalog = await read(path => import(path));
  expect(catalog.caption('kiln.banner')).toBe('Old banner');
});
