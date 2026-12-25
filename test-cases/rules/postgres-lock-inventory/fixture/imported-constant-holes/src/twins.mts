import twinSql from "sql-template-strings";
import { query } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE, PLAIN_TEXT, DAY_MS, STATUSES, LIMITS, Status, ENABLED } from "./constants.mts";

// The twin tag binds every interpolation: nothing here can hold a lock, and
// every value is an ordinary bind, so all of it stays clean.
export async function twins() {
  await query(twinSql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`); // CLEAN
  await query(twinSql`SELECT id FROM members WHERE name = ${PLAIN_TEXT}`); // CLEAN
  await query(twinSql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`); // CLEAN
}

// The same imported constants through the twin tag: every value binds.
export async function boundTwins() {
  await query(twinSql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`); // CLEAN
  await query(twinSql`SELECT id FROM members WHERE status = ANY(${STATUSES})`); // CLEAN
  await query(twinSql`SELECT id FROM members LIMIT ${LIMITS.page}`); // CLEAN
  await query(twinSql`SELECT id FROM members WHERE status = ${Status.Active}`); // CLEAN
  await query(twinSql`SELECT id FROM members WHERE enabled = ${ENABLED}`); // CLEAN
}
