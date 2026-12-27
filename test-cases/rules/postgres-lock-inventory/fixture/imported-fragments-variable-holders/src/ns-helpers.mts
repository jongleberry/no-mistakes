import { sql } from "@example/db";
import * as fragments from "./spread-fragments.mts";

export function nsActiveRows() {
  return sql`SELECT id FROM members WHERE ${fragments.ACTIVE_LOCKED}`;
}
export function nsPlainRows() {
  return sql`SELECT id FROM members LIMIT ${fragments.PLAIN_LIMIT}`;
}
