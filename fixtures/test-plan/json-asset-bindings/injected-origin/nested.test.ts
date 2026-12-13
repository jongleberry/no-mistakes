import { expect, test } from 'vitest';
import * as helpers from './shared/load';

test('a nested call keeps the callback origin', async () => {
  const catalog = await helpers.nested(path => import(path))();
  expect(catalog.caption('kiln.banner')).toBe('Old banner');
});
