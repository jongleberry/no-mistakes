import type { SessionExecutor } from "./db.mjs";
import sql from "./sql.mjs";

type Widget = { id: string };

async function writeDate(id: string, at: Date, query: SessionExecutor) {
  await query(sql`UPDATE widgets SET seen_at = ${at} WHERE id = ${id}`);
}

export async function booleanDateReads(query: SessionExecutor, at: Date | null) {
  const missing = at == null;
  if (missing) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  if (!!at) return writeDate(row.id, at, query);
}

export async function typeGuardedDate(query: SessionExecutor, at: Date | string) {
  if (typeof at === "string") return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function coerciveDateRead(query: SessionExecutor, at: Date) {
  if (+at < 0) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}
