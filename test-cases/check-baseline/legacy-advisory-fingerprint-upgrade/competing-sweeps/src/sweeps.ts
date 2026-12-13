import { execute, sql } from '@example/db';

export function firstSweeps() {
  const base = sql`SELECT id FROM jobs`;
  execute(sql`${base} WHERE updated_at > $1 ORDER BY updated_at LIMIT $2`);
  execute(sql`${base} WHERE modified_at > $1 ORDER BY modified_at LIMIT $2`);
}

export function secondSweep() {
  const base = sql`SELECT id FROM jobs`;
  execute(sql`${base} WHERE updated_at > $1 ORDER BY updated_at LIMIT $2`);
}
