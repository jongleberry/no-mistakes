import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";

// This tag writes a fragment into the text, and binds any other value.
export function scoped({ ownerId, filter }: { ownerId: string; filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE owner_id = ${ownerId} AND ${filter}`;
}

export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function appended({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE `.append(filter);
}

interface Options {
  ownerId: string;
  filter: SQLStatement;
}
export function named({ ownerId, filter }: Options) {
  const statement = sql`SELECT id FROM members WHERE owner_id = ${ownerId}`;
  return sql`${statement} AND ${filter}`;
}

function whole(args: Options) {
  const statement = sql`SELECT id FROM members WHERE owner_id = ${args.ownerId}`;
  return sql`${statement} AND ${args.filter}`;
}
export function spread(options: Options) {
  return whole({ ...options, filter: sql`active FOR UPDATE` });
}
