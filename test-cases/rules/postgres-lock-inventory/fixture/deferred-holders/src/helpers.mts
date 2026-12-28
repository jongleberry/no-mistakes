import { sql } from "@example/db";
import type { SQLStatement } from "sql-template-strings";
export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
export function validate<T>(value: T): T {
  if (!value) throw new Error("missing options");
  return value;
}
