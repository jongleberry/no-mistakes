import { expect, test } from 'vitest';
import { load } from '../shared/load';

test('the project follows a reader outside its root', async () => {
  const catalog = await load(path => import(path));
  expect(catalog.caption('kiln.banner')).toBe('Old banner');
});
