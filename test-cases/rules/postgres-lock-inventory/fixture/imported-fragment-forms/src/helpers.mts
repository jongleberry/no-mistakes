import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
import * as fragments from "./fragments.mts";

export function namespaceRows() {
  return sql`SELECT id FROM members WHERE ${fragments.ACTIVE_LOCKED}`;
}

export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
