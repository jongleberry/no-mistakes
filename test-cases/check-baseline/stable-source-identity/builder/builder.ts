import { sql } from '@example/db';

export function buildSameLine(flag: boolean) {
  const statement = sql``;
  statement.append(flag ? sql`SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1` : sql`SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $2`);
  return statement;
}
