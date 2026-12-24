import { query, sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE, PLAIN_TEXT } from "./constants.mts";
import { activeMembers } from "./helpers.mts";

// A hole naming an imported constant may splice a fragment into the text.
export async function constants() {
  await query(activeMembers()); // GAP
  await query(sql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`); // GAP
  await query(sql`SELECT id FROM members WHERE name = ${PLAIN_TEXT}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`); // CLEAN
}
