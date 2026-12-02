import type { SessionExecutor } from "./db.mjs";
import sql from "./sql.mjs";

type Widget = { id: string };

async function writeDate(id: string, at: Date, query: SessionExecutor) {
  await query(sql`UPDATE widgets SET seen_at = ${at} WHERE id = ${id}`);
}

export async function identityGuardedDate(
  query: SessionExecutor,
  at: Date,
  previous: Date,
  excluded: Date,
) {
  const changed = previous !== at;
  if (!changed || at === excluded) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}
