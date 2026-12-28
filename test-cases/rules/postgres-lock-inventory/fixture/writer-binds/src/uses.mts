import { query, sql } from "@example/db";
import { DEFAULT_ID, LOCKED } from "./values.mts";

function byId(id) {
  return sql`SELECT id FROM members WHERE id = ${id}`;
}

function byDate(id, date) {
  return sql`SELECT id FROM members WHERE created_at > ${date} AND id = ${id}`;
}

function Tail() { return LOCKED; }
class Clause { constructor() { return LOCKED; } }

export async function forms(input, rows) {
  await query(byDate(DEFAULT_ID, new Tail())); // GAP
  await query(byDate(DEFAULT_ID, new Clause())); // GAP
  await query(byId(input?.id ?? DEFAULT_ID)); // CLEAN
  await query(byDate(DEFAULT_ID, rows[0])); // GAP
  await query(byDate(DEFAULT_ID, input.make())); // GAP
  await query(byId(input.id ?? DEFAULT_ID)); // CLEAN
  await query(byId(LOCKED)); // LOCK
}
