import { query, sql } from "@example/db";
import PAGE from "./config.mts";
import LOCK from "./lock.mts";
import { page } from "./helpers.mts";

export async function read() {
  await query(sql`SELECT id FROM members LIMIT ${PAGE}`); // CLEAN
  await query(page()); // CLEAN
  await query(sql`SELECT id FROM members ${LOCK}`); // GAP
}

import NESTED from "./nested.mts";
import MISSING from "./missing.mts";

export async function uncertain() {
  await query(sql`SELECT id FROM members ${NESTED}`); // GAP
  await query(sql`SELECT id FROM members ${MISSING}`); // GAP
}
