import { sql } from '@example/db';

export function buildFilter() {
  const statement = sql``;
  statement.append(sql`SELECT id FROM items WHERE id IS NULL OR id = 1`);
  return statement;
}
