import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
import * as fragments from "./fragments.mts";

export function namespaceRows() {
  return sql`SELECT id FROM members WHERE ${fragments.ACTIVE_LOCKED}`;
}

export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function untagged({ filter }) {
  return `SELECT id FROM members WHERE ${filter}`;
}

export function localText({ fragments }: { fragments: SQLStatement }) {
  return `SELECT id FROM members WHERE ${fragments.ACTIVE_LOCKED}`;
}

export function shadowPair({ fragments, filter }: { fragments: SQLStatement; filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter} AND ${fragments.ACTIVE_LOCKED}`;
}

export function shadowBuilder({ fragments }: { fragments: SQLStatement }) {
  const q = sql`SELECT id FROM members WHERE `;
  q.append(fragments.ACTIVE_LOCKED);
  return q;
}
