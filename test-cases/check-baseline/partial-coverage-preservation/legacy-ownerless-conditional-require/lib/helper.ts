import { sql } from '@example/db';

export function buildFilter() {
  return sql`SELECT id FROM items WHERE id IS NULL OR id = 1`;
}
