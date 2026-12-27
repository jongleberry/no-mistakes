import { query, sql } from "@example/db";
import { DEFAULT_ID, LOCKED } from "./values.mts";

function byId(id) {
  return sql`SELECT id FROM members WHERE id = ${id}`;
}

function byDate(id, date) {
  return sql`SELECT id FROM members WHERE created_at > ${date} AND id = ${id}`;
}

function localId() {
  return 7;
}

export async function read(input: { id?: number; date: string; pending: Promise<number> }) {
  await query(byId(input.id ?? DEFAULT_ID));
  await query(byId(input.id || DEFAULT_ID));
  await query(byDate(DEFAULT_ID, new Date()));
  await query(byDate(DEFAULT_ID, new URL(input.date)));
  await query(byDate(DEFAULT_ID, await input.pending));
  await query(byDate(DEFAULT_ID, `day-${input.id}`));
  await query(byDate(DEFAULT_ID, localId()));
  await query(byDate(DEFAULT_ID, input.date.trim()));
  await query(byDate(DEFAULT_ID, input.date.slice(1)));

  await query(byId(input.id ?? LOCKED)); // LOCK
  await query(byId(input.id || LOCKED)); // LOCK
  await query(byDate(LOCKED, new Date())); // LOCK
  await query(byDate(LOCKED, new URL(input.date))); // LOCK
  await query(byId(LOCKED)); // LOCK
}
