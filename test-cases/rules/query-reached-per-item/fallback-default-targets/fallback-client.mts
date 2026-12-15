import { advisoryLockPool, unrelatedPool, writePool } from 'database-client';

export async function fallbackConfiguredPools(ids: string[]) {
  const client = (await writePool.connect()) ?? (await advisoryLockPool.connect());
  for (const id of ids) await client.query('SELECT $1', [id]);
}

export async function fallbackWithUnrelatedPool(ids: string[]) {
  const client = (await writePool.connect()) ?? (await unrelatedPool.connect());
  for (const id of ids) await client.query('SELECT $1', [id]);
}
