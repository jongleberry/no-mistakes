import { sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE } from "./constants.mts";
export function activeMembers() {
  return sql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`;
}
export function firstMembers() {
  return sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`;
}
