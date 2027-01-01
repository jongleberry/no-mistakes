import { write } from '@data-stores/psql';

export async function guardedOpaque(id: string, flag: boolean, nextFlag: boolean): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!flag) {
    return guardedOpaque(id, nextFlag, nextFlag);
  }
}

export async function spreadGuard(id: string, flag: boolean, args: Parameters<typeof spreadGuard>): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!flag) {
    return spreadGuard(...args);
  }
}
