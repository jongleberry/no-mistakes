import { sql } from "@example/db";

export function g(filter: unknown) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function f({ filter }: { filter: unknown }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
