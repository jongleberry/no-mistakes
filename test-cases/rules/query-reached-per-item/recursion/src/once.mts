import { write, withTransaction } from '@data-stores/psql';

export async function ensureWithTx(
  id: string,
  tx?: { run: (sql: string) => Promise<void> },
): Promise<void> {
  if (!tx) {
    return withTransaction((client) => ensureWithTx(id, client));
  }
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
}

export async function retryOnce(id: string, retried = false): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!retried) {
    return retryOnce(id, true);
  }
}

export async function retryAttemptZero(id: string, attempt = 0): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (attempt === 0) {
    return retryAttemptZero(id, 1);
  }
}
