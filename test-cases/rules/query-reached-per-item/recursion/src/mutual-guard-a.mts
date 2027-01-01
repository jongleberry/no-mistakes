import { write } from '@data-stores/psql';
import { guardStepB } from './mutual-guard-b.mts';

export async function guardStepA(
  id: string,
  tx?: { run: (sql: string) => Promise<void> },
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!tx) {
    return guardStepB(id, { x: 1 });
  }
}
