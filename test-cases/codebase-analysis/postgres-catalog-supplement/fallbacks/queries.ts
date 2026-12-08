import { query } from '@example/db';

export async function lockUnordered(ids: number[]) {
  return query('SELECT id FROM deliveries WHERE id = ANY($1) FOR UPDATE', [ids]);
}

export async function readAll() {
  return query('SELECT id FROM deliveries');
}
