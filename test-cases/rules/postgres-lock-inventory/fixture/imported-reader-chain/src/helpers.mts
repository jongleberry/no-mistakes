import { sql } from "@example/db";
import type { SQLStatement } from "sql-template-strings";
import { locked } from "./fragments.mts";

export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function memberFiltered(options: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${options.filter}`;
}

export function replace(options: { filter: SQLStatement }) {
  options.filter = locked;
}
