import { expect, test } from 'vitest';
import { read as run } from './shared';
import * as callbacks from './reader';

test('a re-exported namespace callback', async () => {
  const catalog = await run(callbacks.callback);
  expect(catalog.caption('kiln.banner')).toBe('Imported callback');
});
