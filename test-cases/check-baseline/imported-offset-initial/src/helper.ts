import { sql } from '@example/db';

export function statement() {
  return sql`SELECT id FROM orders
OFFSET 1`;
}
