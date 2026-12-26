import { it } from 'vitest';
import { loadList } from './client';

it('larch list', async () => {
  await loadList('/list');
});
