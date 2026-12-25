import { query, sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE, PLAIN_TEXT, DAY_MS, STATUSES, LIMITS, Status, ENABLED, threshold, NEGATIVE_OFFSET } from "./constants.mts";
import { DAY_MS as BARREL_DAY_MS } from "./barrel.mts";
import { PAGE_SIZE } from "@acme/limits";
import { activeMembers, firstMembers } from "./helpers.mts";

// A hole naming an imported constant may splice a fragment into the text.
export async function constants() {
  await query(activeMembers()); // GAP
  await query(sql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`); // GAP
  await query(sql`SELECT id FROM members WHERE name = ${PLAIN_TEXT}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`); // CLEAN
}

// A hole naming a bound imported constant stays read: calculations, arrays,
// objects of plain values, enum members, booleans, a `let`, a negative
// number, a barrel re-export and a name from a package are all bound values.
export async function boundConstants() {
  await query(sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE status = ANY(${STATUSES})`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${LIMITS.page}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE status = ${Status.Active}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE enabled = ${ENABLED}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE score > ${threshold}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE age_ms > ${BARREL_DAY_MS}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${PAGE_SIZE}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE score > ${NEGATIVE_OFFSET}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${LIMITS.missing}`); // CLEAN
  await query(firstMembers()); // CLEAN
}
