import { query, sql } from '@example/db';

export async function sweepOrders(after: string, limit: number) {
  return query(sql`SELECT id FROM orders WHERE updated_at > ${after} ORDER BY updated_at LIMIT ${limit}`);
}

export async function repairOrders(after: string, limit: number) {
  // no-mistakes-disable-next-line postgres-sql-shape-policy: idempotent repair sweep
  return query(sql`SELECT id FROM orders WHERE updated_at > ${after} ORDER BY updated_at LIMIT ${limit}`);
}
