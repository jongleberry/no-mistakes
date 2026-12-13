import { sql } from '@example/db';

export function sharedShapeQuery() {
  return sql`SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1 LIMIT 5`;
}
