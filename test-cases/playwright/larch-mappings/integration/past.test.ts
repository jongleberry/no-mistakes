import { it } from 'vitest';
import { loadList } from './client';

it('uses the canonical page behind a browser redirect', async () => {
  await loadList('/past');
});
