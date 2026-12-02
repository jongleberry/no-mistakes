import type { SessionExecutor } from "./db.mjs";
import sql from "./sql.mjs";

type Widget = { id: string; timestamp: number };

async function writeDate(id: string, at: Date | null, query: SessionExecutor) {
  await query(sql`UPDATE widgets SET seen_at = ${at} WHERE id = ${id}`);
}

export async function repeatedScalar(query: SessionExecutor) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  const year = 2020;
  return writeDate(row.id, new Date(year, 0, year), query);
}

export async function unmutatedDate(query: SessionExecutor, at: Date | null) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function mutatedDate(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  at.setTime(row.timestamp);
  return writeDate(row.id, at, query);
}

export async function cyclicDate(query: SessionExecutor) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  // @ts-expect-error The self-reference exercises cycle detection in the rule.
  const at: Date = new Date(at);
  return writeDate(row.id, at, query);
}

export async function dateGetter(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  if (at.toISOString() < "2020-01-01") return;
  return writeDate(row.id, at, query);
}

export async function destructuredDateSetter(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  const { setTime } = at;
  setTime(row.timestamp);
  return writeDate(row.id, at, query);
}

export async function storedDateSetter(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(sql`SELECT id, timestamp FROM widgets`);
  const row = rows[0];
  if (!row) return;
  const setters = { setTime: at.setTime };
  setters.setTime(row.timestamp);
  return writeDate(row.id, at, query);
}
