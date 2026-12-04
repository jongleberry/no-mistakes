import { beginTransaction } from '@example/db';

function lockThrough(execute) {
  return execute('SELECT id FROM users WHERE id = 11 FOR UPDATE');
  throw new Error('unreachable');
}

export async function detachedAlias() {
  await using tx = await beginTransaction();
  const run = tx.query;
  await lockThrough(run);
}
