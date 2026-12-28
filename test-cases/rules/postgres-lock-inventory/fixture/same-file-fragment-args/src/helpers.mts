import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";

export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function memberFiltered(options: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${options.filter}`;
}
