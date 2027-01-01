import { read } from '@data-stores/psql';
import { stepB } from './mutual-b.mts';

export async function stepA(ids: string[], depth: number): Promise<void> {
  if (depth <= 0) return;
  await read('SELECT id FROM items WHERE id = ANY($1)', [ids]);
  await stepB(ids, depth - 1);
}
