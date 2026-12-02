import type { SessionExecutor } from "./db.mjs";
import sql from "./sql.mjs";

type Widget = { id: string };

async function writeDate(id: string, at: Date, query: SessionExecutor) {
  await query(sql`UPDATE widgets SET seen_at = ${at} WHERE id = ${id}`);
}

export async function repeatedDateBind(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(
    sql`SELECT id FROM widgets WHERE opened_at <= ${at} AND closed_at >= ${at as Date}`,
  );
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function untrustedTagEscape(
  query: SessionExecutor,
  at: Date,
  tag: (strings: TemplateStringsArray, ...values: unknown[]) => unknown,
) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  tag`seen at ${at}`;
  return writeDate(row.id, at, query);
}

export async function nullGuardedDate(query: SessionExecutor, at: Date | null) {
  if (at === null) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}
