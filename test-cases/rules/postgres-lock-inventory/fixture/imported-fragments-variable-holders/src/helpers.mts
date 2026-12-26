import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
export function nestedFiltered(options: { inner: { filter: SQLStatement } }) {
  return sql`SELECT id FROM members WHERE ${options.inner.filter}`;
}
