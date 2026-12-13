import { expect, test } from 'vitest';
import { load } from './shared/load';
import { lookup as fetchModule } from './reader/resolve';

test('an imported loader resolves beside its declaration', async () => {
  const catalog = await load(fetchModule);
  expect(catalog.caption('kiln.banner')).toBe('Imported callback');
});
