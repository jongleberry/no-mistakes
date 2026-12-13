import { sql } from '@example/db';

export function orderQuery() {
  return sql`SELECT id FROM orders WHERE id IS NULL OR id = 1`;
}
