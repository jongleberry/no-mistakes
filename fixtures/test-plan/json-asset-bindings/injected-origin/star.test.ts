import { expect, test } from 'vitest';
import { nested } from './shared';
import * as callbacks from './reader/resolve';

test('computed callback through a star cycle', async () => {
  const catalog = await nested(callbacks['lookup'])();
  expect(catalog.caption('kiln.banner')).toBe('Imported callback');
});
