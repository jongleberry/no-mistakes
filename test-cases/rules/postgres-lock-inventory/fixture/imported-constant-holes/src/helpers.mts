import { sql } from "@example/db";
import { ACTIVE_LOCKED } from "./constants.mts";
export function activeMembers() {
  return sql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`;
}
